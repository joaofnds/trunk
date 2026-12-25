import { type ChildProcess, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { CliRuns } from "./cli-runs.js";
import type { HeardEvents } from "./heard-events.js";
import {
	accountsEnvironment,
	hostBinary,
	hostEnvironment,
	otherMachineEnvironment,
} from "./host-environment.js";
import { OtherMachines } from "./other-machines.js";
import { StalledHostSampler } from "./stalled-host.js";
import { isStarved, starve } from "./starved-commands.js";
import { type ReachedAs, Tailnet } from "./tailnet.js";

/** Names what the path of each home in a run of the suite starts with. */
export const HOME_PREFIX = "TRUNK_APP_HOME_PREFIX";

/** One `RepositoryBuilder` verb, as the host protocol carries it. */
export type SpecStep =
	| { readonly step: "file"; readonly path: string; readonly content: string }
	| {
			readonly step: "binaryFile";
			readonly path: string;
			readonly bytes: readonly number[];
	  }
	| { readonly step: "removeFile"; readonly path: string }
	| { readonly step: "commit"; readonly message: string; readonly at?: number }
	| { readonly step: "branch"; readonly name: string }
	| { readonly step: "tag"; readonly name: string }
	| { readonly step: "checkout"; readonly name: string }
	| { readonly step: "merge"; readonly branch: string }
	| { readonly step: "remote"; readonly name: string }
	| {
			readonly step: "trackUpstream";
			readonly remote: string;
			readonly branch: string;
	  }
	| { readonly step: "push"; readonly remote: string; readonly branch: string }
	| {
			readonly step: "remoteCommit";
			readonly remote: string;
			readonly branch: string;
			readonly path: string;
			readonly content: string;
			readonly message: string;
	  }
	| {
			readonly step: "worktree";
			readonly name: string;
			readonly branch: string;
	  }
	| {
			readonly step: "worktreeFile";
			readonly worktree: string;
			readonly path: string;
			readonly content: string;
	  };

export interface RepoSpec {
	readonly steps: readonly SpecStep[];
}

export type EventHandler = (event: string, payload: unknown) => void;

/** What the webview is answered with when it asks for what an asset URL names. */
export interface AssetResponse {
	readonly status: number;
	/** Every header of the answer, by its lowercase name. */
	readonly headers: Readonly<Record<string, string>>;
	readonly bytes: readonly number[];
}

interface HostOptions {
	/** Reach other machines on a tailnet whose every machine is this one, as
	 *  `Tailnet` says. Without it the host is given no Tailscale client to run. */
	readonly otherMachines?: boolean | undefined;
	/** Who Serve on those machines says a connection comes from. The machines'
	 *  owner unless a test says otherwise. */
	readonly reachedAs?: ReachedAs | undefined;
	/** The accounts a person signs in to on this machine, which decide whether
	 *  it may share. One account unless a test says otherwise, never the accounts
	 *  of the machine the tests run on. */
	readonly accounts?: readonly string[] | undefined;
}

interface Pending {
	readonly resolve: (value: unknown) => void;
	readonly reject: (reason: unknown) => void;
	/** Runs on the reply line itself, ahead of any line read behind it. */
	readonly onReply: ((value: unknown) => void) | undefined;
	/** What the host was asked to do, and when, so a wait that expires can say
	 *  which round trip never came back. */
	readonly label: string;
	readonly startedAt: number;
	readonly stallTimer: NodeJS.Timeout;
}

/**
 * How long `shutdown` gives the host to exit by itself, which it does in
 * milliseconds and which is what removes the repositories it seeded. A host
 * that has stopped answering never reads the verb, so it is killed after this.
 */
const SHUTDOWN_GRACE_MS = 5_000;

/**
 * A spawned host process: the real Trunk application on `MockRuntime`, reached
 * over newline-delimited JSON. One client is one process is one test.
 */
export class HostClient {
	readonly otherMachines: OtherMachines;
	private readonly child: ChildProcess;
	private readonly pending = new Map<number, Pending>();
	/** Commands `invoke` has entered and not yet returned from, which spans the
	 *  stall knob's delay as well as the round trip itself. */
	private readonly entered = new Set<{ cmd: string; startedAt: number }>();
	private readonly handlers: EventHandler[] = [];
	private readonly cliRuns = new CliRuns();
	private nextId = 1;
	private stderr = "";
	private exited: string | null = null;
	private closing = false;
	private removed = false;
	private readonly sampler = new StalledHostSampler(this);

	/** Invariant 7: a crashed test that skips `teardown` must not leave a host
	 *  process holding a tempdir. */
	private readonly reap = () => {
		this.child.kill("SIGKILL");
		this.otherMachines.kill();
		rmSync(this.home, { recursive: true, force: true });
	};

	private constructor(
		child: ChildProcess,
		readonly home: string,
		tailnet: Tailnet | null,
	) {
		this.child = child;
		this.otherMachines = new OtherMachines({
			home,
			cliRuns: this.cliRuns,
			tailnet,
		});
	}

	get pid(): number {
		if (this.child.pid === undefined) throw new Error("the host never started");

		return this.child.pid;
	}

	/** Whether the process never started, has exited or was asked to. */
	get ended(): boolean {
		return this.child.pid === undefined || this.closing || this.exited !== null;
	}

	static async spawn(options: HostOptions = {}): Promise<HostClient> {
		const home = mkdtempSync(
			process.env[HOME_PREFIX] ?? join(tmpdir(), "trunk-app-host-"),
		);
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
	 * A wait that expires can otherwise say only that the DOM never changed. An
	 * outstanding command with an age says the host is slow or stuck; nothing
	 * outstanding says the host answered and the frontend did not act on it.
	 * Those want different fixes, and this is what tells them apart. Never
	 * throws, because it runs on a path that is already failing.
	 */
	describeOutstanding(): string {
		const now = Date.now();
		const invokes = Array.from(this.entered).map(
			({ cmd, startedAt }) =>
				`  invoke ${cmd}, outstanding ${now - startedAt}ms`,
		);
		const requests = Array.from(this.pending.entries()).map(
			([id, { label, startedAt }]) =>
				`  request #${id} ${label}, outstanding ${now - startedAt}ms`,
		);
		const waiting = [...invokes, ...requests];
		const commands =
			waiting.length > 0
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
			if (isStarved(cmd)) await starve();
			return (await this.request(
				{ verb: "invoke", cmd, args },
				onReply as ((value: unknown) => void) | undefined,
			)) as T;
		} finally {
			this.entered.delete(entry);
		}
	}

	async emit<Name extends keyof HeardEvents>(
		event: Name,
		payload: HeardEvents[Name],
	): Promise<void> {
		await this.request({ verb: "emit", event, payload });
	}

	/**
	 * Runs the `trunk` CLI the way an agent does, in this host's environment, so
	 * it writes the review store the host reads. Resolves to what it printed and
	 * rejects when it exits non-zero, or when the host shuts down before it exits.
	 * `onOutput` sees what it prints as it prints it, for a verb that never exits.
	 */
	cli(
		args: readonly string[],
		onOutput?: (chunk: string) => void,
	): Promise<string> {
		return this.cliRuns.start(
			args,
			{ env: hostEnvironment(this.home) },
			onOutput,
		);
	}

	/** The watcher's report of a change to `paths`, relative to `repo`, made
	 *  through the function the watcher itself calls. No paths reports the
	 *  unscoped form. */
	async worktreeChange(repo: string, paths: readonly string[]): Promise<void> {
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
	 * application left running on other machines is `OtherMachines.leftRunning`.
	 */
	async quit({ graceMs = SHUTDOWN_GRACE_MS } = {}): Promise<void> {
		if (this.closing) return;
		this.closing = true;
		this.cliRuns.end();
		if (this.exited) return;

		this.send({ id: this.nextId++, verb: "shutdown" });
		await this.exitedWithin(graceMs);
		this.child.kill("SIGKILL");
		await this.reaped();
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
			await this.otherMachines.haveLeftNothing();
		} finally {
			await this.otherMachines.close();
			rmSync(this.home, { recursive: true, force: true });
		}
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
			const stallTimer = this.sampler.watch(`request #${id} ${label}`);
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
		const startup = this.sampler.watch("startup, before its ready line");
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
		this.sampler.answered(
			`request #${message.id} ${waiter.label}`,
			waiter.startedAt,
		);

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

function requireStream<T>(stream: T | null): T {
	if (!stream) throw new Error("the host was spawned without piped stdio");
	return stream;
}
