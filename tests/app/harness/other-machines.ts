import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import type { CliRuns } from "./cli-runs.js";
import {
	hostEnvironment,
	otherMachineEnvironment,
} from "./host-environment.js";
import type { Tailnet } from "./tailnet.js";
import { waitFor } from "./wait.js";

export interface OtherMachinesParts {
	/** The home of the host's own machine. */
	readonly home: string;
	readonly cliRuns: CliRuns;
	/** Absent when the host reaches no other machine. */
	readonly tailnet: Tailnet | null;
}

/** The machines a host reaches over its tailnet, each of which is this one
 *  under a home of its own. */
export class OtherMachines {
	private readonly home: string;
	private readonly cliRuns: CliRuns;
	private readonly tailnet: Tailnet | null;

	constructor({ home, cliRuns, tailnet }: OtherMachinesParts) {
		this.home = home;
		this.cliRuns = cliRuns;
		this.tailnet = tailnet;
	}

	/** Has the Trunk on the other machines list `paths` as its recent
	 *  repositories, as the preferences it keeps there say. */
	listRecent(paths: readonly string[]): void {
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
	 *  makes one where the Trunk there never opened it. */
	addWorktree(path: string, below: string): void {
		const there = join(String(otherMachineEnvironment(this.home).HOME), below);
		execFileSync(
			"git",
			["-C", path, "worktree", "add", "-q", "-b", basename(there), there],
			{ env: hostEnvironment(this.home) },
		);
	}

	/**
	 * Runs the `trunk` CLI the way an agent on the other machine does: in
	 * `directory` there, under that machine's home, so it reads and writes the
	 * review store a server the host starts there uses.
	 */
	cli(args: readonly string[], directory: string): Promise<string> {
		return this.cliRuns.start(args, {
			env: otherMachineEnvironment(this.home),
			cwd: directory,
		});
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

	/** The sessions on other machines that still run, and the connections the
	 *  host made that are still open, once each has had the time a wait gives it
	 *  to end. None when the application left nothing of its own running there. */
	async leftRunning(): Promise<string[]> {
		await this.haveLeftNothing().catch(() => {});

		return this.tailnet?.leftRunning() ?? [];
	}

	/** Returns once nothing the host began on other machines runs and no
	 *  connection it made is open. It asks on every look, since a host still going
	 *  may begin more. */
	async haveLeftNothing(): Promise<void> {
		await waitFor(
			"the sessions and connections on other machines to end",
			() => (this.tailnet?.leftRunning().length ? null : true),
		);
	}

	/** Ends the servers on those machines once what they do has finished. */
	async close(): Promise<void> {
		await this.tailnet?.close();
	}

	/** Ends those servers at once. */
	kill(): void {
		this.tailnet?.kill();
	}

	private requireTailnet(): Tailnet {
		if (!this.tailnet) throw new Error("the host reaches no other machine");

		return this.tailnet;
	}
}
