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
import { endGroupOf, killGroupOf } from "./processes.js";
import { StalledHostSampler } from "./stalled-host.js";
import { isStarved, starve } from "./starved-commands.js";
import { type ReachedAs, Tailnet } from "./tailnet.js";

export const HOME_PREFIX = "TRUNK_APP_HOME_PREFIX";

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

export interface AssetResponse {
	readonly status: number;
	/** By lowercase name. */
	readonly headers: Readonly<Record<string, string>>;
	readonly bytes: readonly number[];
}

interface HostOptions {
	readonly otherMachines?: boolean | undefined;
	readonly reachedAs?: ReachedAs | undefined;
	/** The accounts a person signs in to on this machine, which decide whether
	 *  it may share. One account unless a test says otherwise, never the accounts
	 *  of the machine the tests run on. */
	readonly accounts?: readonly string[] | undefined;
	/** The zone this machine's clock shows, by its IANA name, where a test says
	 *  one. */
	readonly timeZone?: string | undefined;
}

interface Answers {
	readonly seedRepo: string;
	readonly emit: null;
	readonly worktreeChange: null;
	readonly watcherCount: number;
	readonly asset: AssetResponse;
	readonly prepareUpdate: string;
	readonly connectGracePasses: number;
	readonly connectDeadlinePasses: number;
	readonly linkSilenceRunsOut: number;
}

type HostReply = { readonly id: number } & (
	| { readonly ok: unknown }
	| { readonly error: unknown }
	| { readonly hostError: string }
);

type HostMessage =
	| { readonly ready: true }
	| {
			readonly push: "event";
			readonly event: string;
			/** Written as JSON inside the message's own. */
			readonly payload: string;
	  }
	| HostReply;

interface Pending {
	readonly answer: (value: unknown) => void;
	readonly refuse: (reason: unknown) => void;
	readonly label: string;
	readonly startedAt: number;
	readonly stallTimer: NodeJS.Timeout;
}

/**
 * How long `shutdown` gives the host to exit by itself, which it does in
 * milliseconds. A host that has stopped answering never reads the verb, so it
 * is killed after this.
 */
const SHUTDOWN_GRACE_MS = 5_000;

export class HostClient {
	readonly otherMachines: OtherMachines;
	private readonly child: ChildProcess;
	private readonly pending = new Map<number, Pending>();
	private readonly entered = new Set<{ cmd: string; startedAt: number }>();
	private readonly handlers: EventHandler[] = [];
	private readonly cliRuns = new CliRuns();
	private nextId = 1;
	private stderr = "";
	private exited: string | null = null;
	private closing = false;
	private removed = false;
	private readonly sampler = new StalledHostSampler(this);

	private readonly reap = () => {
		if (this.child.pid !== undefined) killGroupOf(this.child.pid);
		this.otherMachines.kill();
		this.removeHome();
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
				...(options.timeZone && { TZ: options.timeZone }),
			},
			stdio: ["pipe", "pipe", "pipe"],
			detached: true,
		});
		const client = new HostClient(child, home, tailnet);

		await client.listen();

		return client;
	}

	/** An outstanding command with an age says the host is slow or stuck. Nothing
	 *  outstanding says the host answered and the frontend did not act on it.
	 *  Never throws, because it runs on a path that is already failing. */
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

	seedRepo(spec: RepoSpec): Promise<string> {
		return this.ask("seedRepo", { spec });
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

			return await this.request({ verb: "invoke", cmd, args }, onReply);
		} finally {
			this.entered.delete(entry);
		}
	}

	async emit<Name extends keyof HeardEvents>(
		event: Name,
		payload: HeardEvents[Name],
	): Promise<void> {
		await this.ask("emit", { event, payload });
	}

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

	async worktreeChange(repo: string, paths: readonly string[]): Promise<void> {
		await this.ask("worktreeChange", { repo, paths });
	}

	watcherCount(): Promise<number> {
		return this.ask("watcherCount");
	}

	asset(url: string): Promise<AssetResponse> {
		return this.ask("asset", { url });
	}

	prepareUpdate(): Promise<string> {
		return this.ask("prepareUpdate");
	}

	/** Has every try at connecting the host is making now go on for longer than
	 *  goes unsaid. Returns how many tries were told so, the ones over by now
	 *  included, so none means no try was being made. */
	connectGracePasses(): Promise<number> {
		return this.ask("connectGracePasses");
	}

	/** Has the time a try at connecting may take run out for every try the host
	 *  is making now, each of which goes on for longer than goes unsaid first.
	 *  Returns how many tries began since this was last asked, the ones over by
	 *  now included, so none means no try was being made. */
	connectDeadlinePasses(): Promise<number> {
		return this.ask("connectDeadlinePasses");
	}

	linkSilenceRunsOut(): Promise<number> {
		return this.ask("linkSilenceRunsOut");
	}

	async inputEnds(): Promise<void> {
		requireStream(this.child.stdin).end();
		await this.reaped();
	}

	async inputEndsBehindARequestToShutDown(): Promise<void> {
		this.send({ id: this.nextId++, verb: "shutdown" });
		await this.inputEnds();
	}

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
			await this.endWhatItLeftRunning(graceMs);
			this.removeHome();
		}
	}

	/** A program still starting when its folder goes aborts, and macOS keeps a
	 *  report of each abort. A git killed at once leaves half of the cache that
	 *  Apple's tools write as it starts. */
	private async endWhatItLeftRunning(graceMs: number): Promise<void> {
		if (this.child.pid === undefined) return;

		await endGroupOf(this.child.pid, graceMs);
	}

	/** A command in a group of its own may still be writing there. */
	private removeHome(): void {
		rmSync(this.home, { recursive: true, force: true, maxRetries: 5 });
	}

	private ask<Verb extends keyof Answers>(
		verb: Verb,
		fields: Readonly<Record<string, unknown>> = {},
	): Promise<Answers[Verb]> {
		return this.request({ verb, ...fields });
	}

	/** Unmounting the application destroys effects, and their
	 *  `plugin:event|unlisten` calls land after `teardown` has moved on. Those
	 *  are never answered, since an answer of `null` would reach code that reads
	 *  it as the command's result.
	 *
	 *  `onReply` runs on the reply line itself, ahead of any line read behind
	 *  it. */
	private request<Answer>(
		body: Record<string, unknown>,
		onReply?: (value: Answer) => void,
	): Promise<Answer> {
		if (this.closing) return new Promise(() => {});

		if (this.exited) return Promise.reject(new Error(this.exited));

		const id = this.nextId++;
		const label = String(body.cmd ?? body.verb);
		const startedAt = Date.now();

		return new Promise((resolve, reject) => {
			const stallTimer = this.sampler.watch(`request #${id} ${label}`);
			this.pending.set(id, {
				answer: (value) => {
					// The host's side names the type, and nothing here checks it.
					const answer = value as Answer;
					onReply?.(answer);
					resolve(answer);
				},
				refuse: reject,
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
					if (!this.closing) waiter.refuse(failure);
				}

				this.pending.clear();
				reject(failure);
			});
		});

		return ready;
	}

	/** True for the `ready` line, which is what `spawn` waits on. */
	private dispatch(message: HostMessage): boolean {
		if ("ready" in message) return true;

		if ("push" in message) this.hear(message.event, message.payload);
		else this.settle(message);

		return false;
	}

	private hear(event: string, written: string): void {
		const payload: unknown = JSON.parse(written);
		for (const handler of this.handlers) handler(event, payload);
	}

	private settle(reply: HostReply): void {
		const waiter = this.pending.get(reply.id);
		if (!waiter) return;

		this.pending.delete(reply.id);
		clearTimeout(waiter.stallTimer);
		this.sampler.answered(
			`request #${reply.id} ${waiter.label}`,
			waiter.startedAt,
		);

		if ("hostError" in reply) waiter.refuse(new Error(reply.hostError));
		else if ("error" in reply) waiter.refuse(reply.error);
		else waiter.answer(reply.ok);
	}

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
