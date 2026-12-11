import {
	type ChildProcess,
	execFile,
	execFileSync,
	spawn,
} from "node:child_process";
import {
	appendFileSync,
	mkdirSync,
	mkdtempSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { createInterface } from "node:readline";
import { writeAccounts } from "./accounts.js";
import { descendantsOf } from "./processes.js";
import { removeStaleStallReports, stallReportPath } from "./stall-reports.js";
import { type ReachedAs, Tailnet } from "./tailnet.js";
import { waitFor } from "./wait.js";

/** One `TestContextBuilder` verb, as the host protocol carries it. */
export type SpecStep =
	| { step: "file"; path: string; content: string }
	| { step: "binaryFile"; path: string; bytes: number[] }
	| { step: "removeFile"; path: string }
	| { step: "commit"; message: string; at?: number }
	| { step: "branch"; name: string }
	| { step: "tag"; name: string }
	| { step: "checkout"; name: string }
	| { step: "merge"; branch: string }
	| { step: "remote"; name: string }
	| { step: "trackUpstream"; remote: string; branch: string }
	| { step: "push"; remote: string; branch: string }
	| {
			step: "remoteCommit";
			remote: string;
			branch: string;
			path: string;
			content: string;
			message: string;
	  }
	| { step: "worktree"; name: string; branch: string }
	| { step: "worktreeFile"; worktree: string; path: string; content: string };

export interface RepoSpec {
	steps: SpecStep[];
}

export type EventHandler = (event: string, payload: unknown) => void;

/** What the webview is answered with when it asks for what an asset URL names. */
export interface AssetResponse {
	status: number;
	/** Every header of the answer, by its lowercase name. */
	headers: Record<string, string>;
	bytes: number[];
}

export interface HostOptions {
	/** Reach other machines on a tailnet whose every machine is this one, as
	 *  `Tailnet` says. Without it the host is given no Tailscale client to run. */
	otherMachines?: boolean;
	/** Who Serve on those machines says a connection comes from. The machines'
	 *  owner unless a test says otherwise. */
	reachedAs?: ReachedAs;
	/** The accounts a person signs in to on this machine, which decide whether
	 *  it may share. One account unless a test says otherwise, never the accounts
	 *  of the machine the tests run on. */
	accounts?: readonly string[];
}

interface Pending {
	resolve: (value: unknown) => void;
	reject: (reason: unknown) => void;
	/** Runs on the reply line itself, ahead of any line read behind it. */
	onReply?: (value: unknown) => void;
	/** What the host was asked to do, and when, so a wait that expires can say
	 *  which round trip never came back. */
	label: string;
	startedAt: number;
	stallTimer: NodeJS.Timeout;
}

const DEFAULT_HOST = "src-tauri/target/debug/examples/app_host";
const DEFAULT_CLI = "src-tauri/target/debug/trunk";

/**
 * How long `shutdown` gives the host to exit by itself, which it does in
 * milliseconds and which is what removes the repositories it seeded. A host
 * that has stopped answering never reads the verb, so it is killed after this.
 */
const SHUTDOWN_GRACE_MS = 5_000;

/**
 * A healthy round trip takes milliseconds and a default wait expires at 5 s, so
 * a host still silent at 4 s is sampled while it is stuck. A hook timeout never
 * reaches the wait's diagnostics, and this is the only record it leaves
 * (TRUNK-413).
 */
const SAMPLE_STALLED_HOST_AFTER_MS = 4_000;

/**
 * Starves a chosen host command, so a wait that only fails on a loaded machine
 * can be made to fail on demand. Seeing a test fail for the reason claimed is
 * the only thing that makes a fix for it trustworthy (TRUNK-62), and these three
 * waits could previously be reproduced only by loading the whole machine.
 *
 * `TRUNK_HOST_STALL_MS` sets the delay; `TRUNK_HOST_STALL_CMD` narrows it to the
 * commands whose name contains that substring, defaulting to all of them. Both
 * are unset in the gate. A stall is paid per command, so a wait costing several
 * round trips pays it several times over.
 */
const STALL_MS = Number(process.env.TRUNK_HOST_STALL_MS ?? "0");
const STALL_CMD = process.env.TRUNK_HOST_STALL_CMD ?? "";

function stalls(cmd: string): boolean {
	return STALL_MS > 0 && cmd.includes(STALL_CMD);
}

function stall(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * A spawned host process: the real Trunk application on `MockRuntime`, reached
 * over newline-delimited JSON. One client is one process is one test.
 */
export class HostClient {
	private readonly child: ChildProcess;
	private readonly pending = new Map<number, Pending>();
	/** Commands `invoke` has entered and not yet returned from, which spans the
	 *  stall knob's delay as well as the round trip itself. */
	private readonly entered = new Set<{ cmd: string; startedAt: number }>();
	private readonly handlers: EventHandler[] = [];
	private readonly cliRuns = new AbortController();
	private nextId = 1;
	private stderr = "";
	private exited: string | null = null;
	private closing = false;
	private removed = false;
	private sampled = false;

	/** Invariant 7: a crashed test that skips `teardown` must not leave a host
	 *  process holding a tempdir. */
	private readonly reap = () => {
		this.child.kill("SIGKILL");
		this.tailnet?.kill();
		rmSync(this.home, { recursive: true, force: true });
	};

	private constructor(
		child: ChildProcess,
		readonly home: string,
		private readonly tailnet: Tailnet | null,
	) {
		this.child = child;
	}

	get pid(): number {
		if (this.child.pid === undefined) throw new Error("the host never started");

		return this.child.pid;
	}

	static async spawn(options: HostOptions = {}): Promise<HostClient> {
		const home = mkdtempSync(join(tmpdir(), "trunk-app-host-"));
		const tailnet = options.otherMachines
			? await Tailnet.start(
					join(home, "tailnet"),
					otherMachineEnvironment(home),
					options.reachedAs ?? "the owner",
				)
			: null;
		const child = spawn(hostBinary(), [], {
			env: {
				...hostEnvironment(home),
				...tailnet?.viewerEnvironment(),
				...accountsEnvironment(home, options.accounts),
			},
			stdio: ["pipe", "pipe", "pipe"],
		});
		const client = new HostClient(child, home, tailnet);

		await client.listen();
		return client;
	}

	/**
	 * What the host was still owed at this instant, and what it printed.
	 *
	 * A wait that expires can otherwise say only that the DOM never changed,
	 * which is why TRUNK-62 sat parked: nobody had ever seen *why* a round trip
	 * failed to return. An outstanding command with an age says the host is slow
	 * or stuck; nothing outstanding says the host answered and the frontend did
	 * not act on it. Those want different fixes, and this is what tells them
	 * apart. Never throws, because it runs on a path that is already failing.
	 */
	describeOutstanding(): string {
		const now = Date.now();
		const invokes = [...this.entered].map(
			({ cmd, startedAt }) =>
				`  invoke ${cmd}, outstanding ${now - startedAt}ms`,
		);
		const requests = [...this.pending.entries()].map(
			([id, { label, startedAt }]) =>
				`  request #${id} ${label}, outstanding ${now - startedAt}ms`,
		);
		const waiting = [...invokes, ...requests];
		const commands = waiting.length
			? `${waiting.length} host command(s) outstanding:\n${waiting.join("\n")}`
			: "no host command outstanding: the host answered everything it was asked";

		return [
			commands,
			this.exited ? `host exited: ${this.exited}` : "host is running",
			`host stderr: ${this.stderr.trim() || "(empty)"}`,
		].join("\n");
	}

	onEvent(handler: EventHandler): void {
		this.handlers.push(handler);
	}

	async seedRepo(spec: RepoSpec): Promise<string> {
		return (await this.request({ verb: "seedRepo", spec })) as string;
	}

	async invoke<T>(
		cmd: string,
		args: unknown = {},
		onReply?: (value: T) => void,
	): Promise<T> {
		// Recorded before the stall, so a command the knob is deliberately
		// starving reads as outstanding rather than as one the host answered.
		const entry = { cmd, startedAt: Date.now() };
		this.entered.add(entry);
		try {
			if (stalls(cmd)) await stall(STALL_MS);
			return (await this.request(
				{ verb: "invoke", cmd, args },
				onReply as ((value: unknown) => void) | undefined,
			)) as T;
		} finally {
			this.entered.delete(entry);
		}
	}

	async emit(event: string, payload: unknown): Promise<void> {
		await this.request({ verb: "emit", event, payload });
	}

	/**
	 * Runs the `trunk` CLI the way an agent does, in this host's environment, so
	 * it writes the review store the host reads. Resolves to what it printed and
	 * rejects when it exits non-zero, or when the host shuts down before it exits.
	 * `onOutput` sees what it prints as it prints it, for a verb that never exits.
	 */
	cli(args: string[], onOutput?: (chunk: string) => void): Promise<string> {
		return this.trunk(args, { env: hostEnvironment(this.home) }, onOutput);
	}

	/** Has the Trunk on the other machines list `paths` as its recent
	 *  repositories, as the preferences it keeps there say. */
	listRecentOnOtherMachines(paths: string[]): void {
		const store = String(otherMachineEnvironment(this.home).TRUNK_DATA_DIR);
		mkdirSync(store, { recursive: true });
		writeFileSync(
			join(store, "trunk-prefs.json"),
			JSON.stringify({
				recent_repos: paths.map((path) => ({
					name: path.split("/").at(-1),
					path,
				})),
			}),
		);
	}

	/** Adds a linked worktree of the repository at `path` at `below` the other
	 *  machines' home, on a new branch named for its folder, as an agent there
	 *  makes one where the Trunk there never opened it, and returns its path
	 *  there. */
	addWorktreeOnOtherMachines(path: string, below: string): string {
		const there = join(String(otherMachineEnvironment(this.home).HOME), below);
		execFileSync(
			"git",
			["-C", path, "worktree", "add", "-q", "-b", basename(there), there],
			{ env: hostEnvironment(this.home) },
		);
		return there;
	}

	/**
	 * Runs the `trunk` CLI the way an agent on the other machine does: in
	 * `directory` there, under that machine's home, so it reads and writes the
	 * review store a server the host starts there uses.
	 */
	cliOnOtherMachine(args: string[], directory: string): Promise<string> {
		return this.trunk(args, {
			env: otherMachineEnvironment(this.home),
			cwd: directory,
		});
	}

	private trunk(
		args: string[],
		where: { env: NodeJS.ProcessEnv; cwd?: string },
		onOutput?: (chunk: string) => void,
	): Promise<string> {
		if (this.closing)
			return Promise.reject(
				new Error(`trunk ${args.join(" ")}: host shut down`),
			);

		return new Promise((resolve, reject) => {
			const run = execFile(
				cliBinary(),
				args,
				{
					...where,
					signal: this.cliRuns.signal,
					killSignal: "SIGKILL",
				},
				(error, stdout, stderr) => {
					if (error)
						reject(
							new Error(`trunk ${args.join(" ")}: ${stderr || error.message}`, {
								cause: error,
							}),
						);
					else resolve(stdout);
				},
			);
			if (onOutput) run.stdout?.on("data", (chunk) => onOutput(String(chunk)));
		});
	}

	/** The watcher's report of a change to `paths`, relative to `repo`, made
	 *  through the function the watcher itself calls. No paths reports the
	 *  unscoped form. */
	async worktreeChange(repo: string, paths: string[]): Promise<void> {
		await this.request({ verb: "worktreeChange", repo, paths });
	}

	/** How many filesystem watches the application holds. Off means zero. */
	async watcherCount(): Promise<number> {
		return (await this.request({ verb: "watcherCount" })) as number;
	}

	/** Asks for `url` as the webview does when an `<img>` names it, through the
	 *  function the asset protocol answers with. */
	async asset(url: string): Promise<AssetResponse> {
		return (await this.request({ verb: "asset", url })) as AssetResponse;
	}

	/** The process of each session a server on another machine began for the
	 *  host, running or ended. */
	servers(): number[] {
		return this.tailnet?.servers() ?? [];
	}

	/** Ends each of those sessions still running, the way a crash does, and
	 *  returns once they have gone. The host may have started another by then,
	 *  since it connects again as soon as a connection ends with a repository
	 *  open. */
	async endServers(): Promise<void> {
		await this.tailnet?.endServers();
	}

	/** Has `machine` refuse every connection from now on and ends the sessions
	 *  running, as a machine that drops off the network does. */
	async stopAnswering(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "not-answering");

		await this.endServers();
	}

	/** Has `machine` take every connection from now on and never answer on it,
	 *  and ends the sessions running, as a machine does whose packets are
	 *  dropped on the way. */
	async hang(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "hanging");

		await this.endServers();
	}

	/** Has `machine` hold every request sent to it from now on until it answers
	 *  again, and ends the sessions running. */
	async holdUntilAnswering(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "late");

		await this.endServers();
	}

	/** How many requests the other machines hold now. */
	holding(): number {
		return this.tailnet?.holding() ?? 0;
	}

	/** Has no connection to `machine` be made from now on, and ends the sessions
	 *  running. Each try still waits, until the host closes its connection. */
	async neverConnect(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "connecting");

		await this.endServers();
	}

	/** The number of each connection the host made that was never answered or
	 *  never made, whether the host still holds it open or not. */
	neverAnswered(): number[] {
		return this.tailnet?.neverAnswered() ?? [];
	}

	/** The number of each of those connections the host still holds open. */
	stillWaiting(): number[] {
		return this.tailnet?.stillWaiting() ?? [];
	}

	/** Begins update preparation the way a downloaded update does, which closes
	 *  admission to ordinary work, and returns the preparation's token. */
	async prepareUpdate(): Promise<string> {
		return (await this.request({ verb: "prepareUpdate" })) as string;
	}

	/** Has every try at connecting the host is making now go on for longer than
	 *  goes unsaid. Returns how many tries were told so, the ones over by now
	 *  included, so none means no try was being made. */
	async connectGracePasses(): Promise<number> {
		return (await this.request({ verb: "connectGracePasses" })) as number;
	}

	/** Has the time a try at connecting may take run out for every try the host
	 *  is making now, each of which goes on for longer than goes unsaid first.
	 *  Returns how many tries began since this was last asked, the ones over by
	 *  now included, so none means no try was being made. */
	async connectDeadlinePasses(): Promise<number> {
		return (await this.request({ verb: "connectDeadlinePasses" })) as number;
	}

	/** Has every link to another machine made now carry nothing for as long as
	 *  a link may, which cuts it. Returns how many links that was. */
	async linkSilenceRunsOut(): Promise<number> {
		return (await this.request({ verb: "linkSilenceRunsOut" })) as number;
	}

	/** Has the link to `machine` stay open and carry nothing either way, and
	 *  every connection to it from then on be taken and never answered, as when
	 *  its lid is closed. */
	quiet(machine: string): void {
		this.requireTailnet().sign(machine, "quiet");
	}

	/** Has `machine` answer connections again. */
	answerAgain(machine: string): void {
		this.requireTailnet().answerAgain(machine);
	}

	/** Closes the host's input, as a runner that died does, and returns once the
	 *  host has ended. */
	async inputEnds(): Promise<void> {
		requireStream(this.child.stdin).end();
		await this.reaped();
	}

	/** Asks the host to shut down and closes its input at once, as a runner does
	 *  that dies while it waits for the host to quit, and returns once the host
	 *  has ended. */
	async inputEndsBehindARequestToShutDown(): Promise<void> {
		this.send({ id: this.nextId++, verb: "shutdown" });
		await this.inputEnds();
	}

	/** Ends the host with `signal`, as the terminal that started it or the system
	 *  does when it tells a process to end, and returns once the host has ended. */
	async endedBy(signal: NodeJS.Signals): Promise<void> {
		this.child.kill(signal);
		await this.reaped();
	}

	/**
	 * Has the application quit, as it does when the user quits it: ends every
	 * CLI run still going and reaps the process, killing one that has not exited
	 * within the grace. A test that times out never sees its CLI exit, and
	 * nothing else would end a `trunk review watch` or a hung run. What the
	 * application left running on other machines is `leftRunning`.
	 */
	async quit({ graceMs = SHUTDOWN_GRACE_MS } = {}): Promise<void> {
		if (this.closing) return;
		this.closing = true;
		this.cliRuns.abort();
		if (this.exited) return;

		this.send({ id: this.nextId++, verb: "shutdown" });
		await this.exitedWithin(graceMs);
		this.child.kill("SIGKILL");
		await this.reaped();
	}

	/** The sessions on other machines that still run, and the connections the
	 *  host made that are still open, once each has had the time a wait gives it
	 *  to end. None when the application left nothing of its own running there. */
	async leftRunning(): Promise<string[]> {
		await this.haveLeftNothing().catch(() => {});

		return this.tailnet?.leftRunning() ?? [];
	}

	/**
	 * Has the application quit, waits for the sessions it began on other
	 * machines to end and the connections it made to close, ends the servers on
	 * those machines, and removes the tempdir `HOME`. A leaked host holds a
	 * tempdir open, so this runs even when the process is already gone. A session
	 * still running would write its store back into a home removed under it.
	 */
	async shutdown({ graceMs = SHUTDOWN_GRACE_MS } = {}): Promise<void> {
		if (this.removed) return;
		this.removed = true;

		await this.quit({ graceMs });
		process.off("exit", this.reap);
		try {
			await this.haveLeftNothing();
		} finally {
			await this.tailnet?.close();
			rmSync(this.home, { recursive: true, force: true });
		}
	}

	/** Returns once nothing the host began on other machines runs and no
	 *  connection it made is open. It asks on every look, since a host still going
	 *  may begin more. */
	private async haveLeftNothing(): Promise<void> {
		await waitFor(
			"the sessions and connections on other machines to end",
			() => (this.tailnet?.leftRunning().length ? null : true),
		);
	}

	private requireTailnet(): Tailnet {
		if (!this.tailnet) throw new Error("the host reaches no other machine");

		return this.tailnet;
	}

	/**
	 * Unmounting the application destroys effects, and their `plugin:event|unlisten`
	 * calls land in microtasks after `teardown` has moved on. A closing client has
	 * nothing left to unregister, so those are never answered rather than written
	 * down a pipe nobody is reading: a window that has closed answers nothing, and
	 * an answer of `null` would reach code that reads it as the command's result.
	 * A host that ended when nobody asked refuses each call with how it ended.
	 */
	private request(
		body: Record<string, unknown>,
		onReply?: (value: unknown) => void,
	): Promise<unknown> {
		if (this.closing) return new Promise(() => {});
		if (this.exited) return Promise.reject(new Error(this.exited));

		const id = this.nextId++;
		const label = String(body.cmd ?? body.verb);
		const startedAt = Date.now();
		return new Promise((resolve, reject) => {
			const stallTimer = this.sampleIfStalled(`request #${id} ${label}`);
			this.pending.set(id, {
				resolve,
				reject,
				onReply,
				label,
				startedAt,
				stallTimer,
			});
			this.send({ id, ...body });
		});
	}

	private sampleIfStalled(waitingOn: string): NodeJS.Timeout {
		const timer = setTimeout(
			() => this.sampleStall(waitingOn),
			SAMPLE_STALLED_HOST_AFTER_MS,
		);
		timer.unref();
		return timer;
	}

	private sampleStall(waitingOn: string): void {
		const pid = this.child.pid;
		if (this.sampled || this.closing || this.exited || pid === undefined)
			return;
		this.sampled = true;

		removeStaleStallReports(tmpdir(), Date.now());
		const path = stallReportPath(tmpdir(), pid);
		const table = ["-A", "-o", "pid=,ppid=,etime=,time=,command="];
		execFile("ps", table, (_, processes) => {
			const children = descendantsOf(processes ?? "", pid);
			const started = children.length
				? `processes the host started, still running (pid ppid elapsed cpu command):\n${children.map((line) => `  ${line}`).join("\n")}`
				: "no process the host started is still running";
			// The log is all CI keeps of a run, so what the host is waiting on goes
			// there, and only the stacks stay in the file.
			process.stderr.write(
				`app host ${pid} has not answered ${waitingOn} in ${SAMPLE_STALLED_HOST_AFTER_MS}ms; ${started}\nsampling it into ${path} (TRUNK-413, TRUNK-500)\n`,
			);
			execFile("sample", [String(pid), "1", "-file", path], () => {
				try {
					appendFileSync(path, `\n${started}\n${this.describeOutstanding()}\n`);
				} catch {}
			});
		});
	}

	private send(line: Record<string, unknown>): void {
		this.child.stdin?.write(`${JSON.stringify(line)}\n`);
	}

	private listen(): Promise<void> {
		process.on("exit", this.reap);
		this.child.stdin?.on("error", () => {});
		this.child.stderr?.on("data", (chunk: Buffer) => {
			this.stderr += chunk.toString();
		});

		const lines = createInterface({ input: requireStream(this.child.stdout) });
		const startup = this.sampleIfStalled("startup, before its ready line");
		const ready = new Promise<void>((resolve, reject) => {
			lines.on("line", (line) => {
				if (this.dispatch(JSON.parse(line))) {
					clearTimeout(startup);
					resolve();
				}
			});
			this.child.on("exit", (code, signal) => {
				clearTimeout(startup);
				this.exited = `the host exited with code ${code}, signal ${signal}\n${this.stderr}`;
				const failure = new Error(this.exited);
				for (const [, waiter] of this.pending) {
					clearTimeout(waiter.stallTimer);
					if (!this.closing) waiter.reject(failure);
				}
				this.pending.clear();
				reject(failure);
			});
		});

		return ready;
	}

	/** Returns true for the `ready` line, which is what `spawn` waits on. */
	private dispatch(message: Record<string, unknown>): boolean {
		if (message.ready === true) return true;

		if (message.push === "event") {
			const payload = JSON.parse(message.payload as string) as unknown;
			for (const handler of this.handlers) {
				handler(message.event as string, payload);
			}
			return false;
		}

		const waiter = this.pending.get(message.id as number);
		if (!waiter) return false;
		this.pending.delete(message.id as number);
		clearTimeout(waiter.stallTimer);
		const took = Date.now() - waiter.startedAt;
		// A stall report says the host had not answered yet. This says when it did,
		// so a slow test's time divides into the host's part and the page's.
		if (took >= SAMPLE_STALLED_HOST_AFTER_MS) {
			process.stderr.write(
				`app host ${this.child.pid} answered request #${message.id} ${waiter.label} after ${took}ms (TRUNK-500)\n`,
			);
		}

		if ("hostError" in message) {
			waiter.reject(new Error(message.hostError as string));
		} else if ("err" in message) {
			waiter.reject(message.err);
		} else {
			waiter.onReply?.(message.ok);
			waiter.resolve(message.ok);
		}
		return false;
	}

	/** Resolves when the host has exited, or after `ms` when it has not. */
	private async exitedWithin(ms: number): Promise<void> {
		const grace = Promise.withResolvers<void>();
		const timer = setTimeout(grace.resolve, ms);

		await Promise.race([this.reaped(), grace.promise]);
		clearTimeout(timer);
	}

	private reaped(): Promise<void> {
		if (this.exited) return Promise.resolve();
		return new Promise((resolve) => this.child.once("exit", () => resolve()));
	}
}

function hostBinary(): string {
	return process.env.TRUNK_APP_HOST ?? join(process.cwd(), DEFAULT_HOST);
}

function cliBinary(): string {
	return process.env.TRUNK_CLI ?? join(process.cwd(), DEFAULT_CLI);
}

/** Points the host at `accounts`, written as dscl prints them under `home`. */
function accountsEnvironment(
	home: string,
	accounts: readonly string[] = ["ada"],
): NodeJS.ProcessEnv {
	const path = join(home, "accounts.plist");
	writeAccounts(path, accounts);
	return { TRUNK_ACCOUNTS: path };
}

/**
 * The host's environment is constructed, never inherited. `HOME` is a fresh
 * tempdir, and `XDG_DATA_HOME` is dropped so Linux resolves under it too, so
 * `app_data_dir()` cannot reach the installed app's store. `TRUNK_DATA_DIR`
 * names the review store inside it for the host and the CLI alike, so neither
 * follows one exported in the shell, and a `target/debug/trunk` last built by a
 * dev-config recipe (`just dev`, `dev-app`), which derives the dev identifier,
 * still writes the store the host reads. The editor
 * variables and the global git config are scrubbed exactly as `justfile:8` does
 * for the Rust suite, or the rebase editor-pin guards pass with the production
 * fix reverted; and `SHELL` is emptied so no host spawns `$SHELL -l -i -c`.
 * `TRUNK_TAILSCALE` names a client that is not there, so a host finds this
 * machine's own Tailscale and its real machines only if a `Tailnet` stand-in
 * says otherwise. `TRUNK_LAUNCHD` keeps the Sharing section's reads off this
 * Mac's launchd, its socket table and the listener's port, so a host finds no
 * listener there and starts none.
 */
function hostEnvironment(home: string): NodeJS.ProcessEnv {
	const env: NodeJS.ProcessEnv = {
		...process.env,
		HOME: home,
		TRUNK_DATA_DIR: join(home, "review-store"),
		SHELL: "",
		GIT_CONFIG_GLOBAL: "/dev/null",
		TRUNK_TAILSCALE: join(home, "no-tailscale"),
		TRUNK_LAUNCHD: "absent",
	};
	delete env.XDG_DATA_HOME;
	delete env.GIT_EDITOR;
	delete env.EDITOR;
	delete env.VISUAL;
	return env;
}

/** The environment a Trunk runs in on another machine: the host's, with that
 *  machine's home and review store. */
function otherMachineEnvironment(home: string): NodeJS.ProcessEnv {
	const there = join(home, "other-machine");

	return {
		...hostEnvironment(home),
		HOME: there,
		TRUNK_DATA_DIR: join(there, "review-store"),
	};
}

function requireStream<T>(stream: T | null): T {
	if (!stream) throw new Error("the host was spawned without piped stdio");
	return stream;
}
