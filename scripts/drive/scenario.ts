import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { rmSync } from "node:fs";
import { inspect } from "node:util";
import { itemAt } from "../../src/lib/item-at.js";
import type { Instance } from "./client.js";
import { type Launch, launch, pidOf, relaunch } from "./launch.js";

interface Run {
	readonly logger: string;
	readonly work: string;
	readonly deadlineMs: number;
}

interface Apps {
	launch(app: Launch): Promise<Instance>;
	relaunch(running: Instance, binary: string): Promise<Instance>;
}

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
		await Promise.all(instances.map(quit));
		activations.process.kill();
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

async function quit(instance: Instance): Promise<void> {
	try {
		await instance.request({ op: "quit" });
	} catch (error) {
		console.error(`${instance.dir} did not quit: ${inspect(error)}`);
		process.exitCode = 1;
	}
}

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
	return lines.filter((line) => pids.includes(itemAt(line.split(" "), 1)));
}
