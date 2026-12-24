/**
 * What the drive scenarios (smoke.ts, native.ts) share: running instances from
 * launch to quit under a log of which application is active, reporting a
 * check, and reading git.
 */

import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { rmSync } from "node:fs";
import type { Instance } from "./client.js";
import { type Launch, launch, pidOf, relaunch } from "./launch.js";

interface Run {
	/** The activation logger (activations.swift). */
	readonly logger: string;
	/** The scenario's own scratch directory, kept with the instances' when a
	 *  check fails. */
	readonly work: string;
	readonly deadlineMs: number;
}

/** Starts the drive instances that the scenario quits and checks at its end. */
interface Apps {
	launch(app: Launch): Promise<Instance>;
	relaunch(running: Instance, binary: string): Promise<Instance>;
}

/**
 * Runs `body`, then quits every instance it launched and checks that none
 * became the active application, by the log kept from before the first launch
 * to after the last quit. Removes the scratch directories when every check
 * passed, and keeps them for inspection otherwise.
 */
export async function driveScenario(
	{ logger, work, deadlineMs }: Run,
	body: (apps: Apps) => Promise<void>,
): Promise<void> {
	const activations = await activationLog(logger);
	const launching = Date.now() / 1000;
	let quitting = 0;
	const instances: Instance[] = [];
	const pids: string[] = [];
	try {
		await body({
			launch: async (app) => {
				const instance = await launch(app, deadlineMs);
				instances.push(instance);
				pids.push(pidOf(instance));
				return instance;
			},
			relaunch: async (running, binary) => {
				const instance = await relaunch(running, binary, deadlineMs);
				pids.push(pidOf(instance));
				return instance;
			},
		});
	} catch (error) {
		console.error(error);
		process.exitCode = 1;
	} finally {
		quitting = Date.now() / 1000;
		const quits = await Promise.allSettled(
			instances.map((instance) => instance.request({ op: "quit" })),
		);
		activations.process.kill();
		for (const [i, quit] of quits.entries()) {
			if (quit.status === "fulfilled") continue;
			console.error(`${instances[i].dir} did not quit: ${quit.reason}`);
			process.exitCode = 1;
		}
	}

	const activated = activatedAmong(activations.lines, pids);
	check(pids.length > 0 && activated.length === 0, {
		ok: `none of the ${pids.length} instances became active (${activations.lines.length - 1} other activations)`,
		failure: `of the instances launched (pids ${pids.join(", ")}), these became active: ${activated.join("; ")}\nlaunched at ${launching}, quit sent at ${quitting}\n${activations.lines.join("\n")}`,
	});

	if (process.exitCode === 1) {
		console.error(
			`kept for inspection: ${[work, ...instances.map((i) => i.dir)].join(", ")}`,
		);
		return;
	}
	for (const instance of instances) {
		rmSync(instance.dir, { recursive: true, force: true });
	}
	rmSync(work, { recursive: true, force: true });
}

/** Every commit summary in the repository, newest first. */
export function gitLog(repo: string): string[] {
	return execFileSync("git", ["log", "--all", "--format=%s"], {
		cwd: repo,
		encoding: "utf8",
	})
		.split("\n")
		.filter(Boolean);
}

/** Prints the outcome and marks the run failed when `passed` is false, without
 *  exiting, so the instances are still quit. */
export function check(
	passed: boolean,
	{ ok, failure }: { readonly ok: string; readonly failure: string },
): void {
	if (passed) {
		console.log(`ok: ${ok}`);
		return;
	}
	console.error(failure);
	process.exitCode = 1;
}

/** Starts the logger and resolves once it has printed its start line. */
function activationLog(
	path: string,
): Promise<{ process: ChildProcess; lines: readonly string[] }> {
	return new Promise((resolve, reject) => {
		const child = spawn(path, [], { stdio: ["ignore", "pipe", "inherit"] });
		const lines: string[] = [];
		let pending = "";
		child.on("error", reject);
		child.stdout.on("data", (chunk) => {
			pending += chunk.toString("utf8");
			const complete = pending.split("\n");
			pending = complete.pop() ?? "";
			lines.push(...complete);
			if (lines.length === complete.length && lines.length > 0) {
				resolve({ process: child, lines });
			}
		});
	});
}

/** The logged activations of any of the processes `pids`, each line being the
 *  logger's time, then the pid of the application that became active. */
function activatedAmong(
	lines: readonly string[],
	pids: readonly string[],
): string[] {
	return lines.filter((line) => pids.includes(line.split(" ")[1]));
}
