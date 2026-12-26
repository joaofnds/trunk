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

interface OtherMachinesParts {
	readonly home: string;
	readonly cliRuns: CliRuns;
	readonly tailnet: Tailnet | null;
}

export class OtherMachines {
	private readonly home: string;
	private readonly cliRuns: CliRuns;
	private readonly tailnet: Tailnet | null;

	constructor({ home, cliRuns, tailnet }: OtherMachinesParts) {
		this.home = home;
		this.cliRuns = cliRuns;
		this.tailnet = tailnet;
	}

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

	addWorktree(path: string, below: string): void {
		const there = join(String(otherMachineEnvironment(this.home).HOME), below);
		execFileSync(
			"git",
			["-C", path, "worktree", "add", "-q", "-b", basename(there), there],
			{ env: hostEnvironment(this.home) },
		);
	}

	cli(args: readonly string[], directory: string): Promise<string> {
		return this.cliRuns.start(args, {
			env: otherMachineEnvironment(this.home),
			cwd: directory,
		});
	}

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

	async stopAnswering(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "not-answering");

		await this.endServers();
	}

	async hang(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "hanging");

		await this.endServers();
	}

	async holdUntilAnswering(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "late");

		await this.endServers();
	}

	holding(): number {
		return this.tailnet?.holding() ?? 0;
	}

	async neverConnect(machine: string): Promise<void> {
		this.requireTailnet().sign(machine, "connecting");

		await this.endServers();
	}

	neverAnswered(): number[] {
		return this.tailnet?.neverAnswered() ?? [];
	}

	stillWaiting(): number[] {
		return this.tailnet?.stillWaiting() ?? [];
	}

	quiet(machine: string): void {
		this.requireTailnet().sign(machine, "quiet");
	}

	answerAgain(machine: string): void {
		this.requireTailnet().answerAgain(machine);
	}

	async leftRunning(): Promise<string[]> {
		await Promise.allSettled([this.haveLeftNothing()]);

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

	async close(): Promise<void> {
		await this.tailnet?.close();
	}

	kill(): void {
		this.tailnet?.kill();
	}

	private requireTailnet(): Tailnet {
		if (!this.tailnet) throw new Error("the host reaches no other machine");

		return this.tailnet;
	}
}
