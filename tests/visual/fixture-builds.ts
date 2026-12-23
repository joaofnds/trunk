import { spawn } from "node:child_process";
import { existsSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "./server.js";

const DEFAULT_FIXTURES = "src-tauri/target/debug/fixtures";

/** Every build's process exits before this returns. When one fails or the
 *  builds are stopped, their directory is deleted then, without waiting for
 *  the pages, so a teardown that vitest also gives up on leaves none behind. */
export async function buildFixtures(
	out: string,
	cases: readonly string[],
	stopped: AbortSignal,
): Promise<void> {
	const binary = process.env.TRUNK_FIXTURES ?? join(ROOT, DEFAULT_FIXTURES);
	const builds = await Promise.allSettled(
		cases.map((fixtureCase) =>
			buildCase(binary, ["build", fixtureCase, "--out", out], stopped),
		),
	);
	const failures = builds
		.filter((build) => build.status === "rejected")
		.map((build) => build.reason);
	if (!stopped.aborted && failures.length === 0) return;

	rmSync(out, { recursive: true, force: true });
	stopped.throwIfAborted();
	throw new AggregateError(failures, "the fixture cases did not all build");
}

/** The bare remotes some cases push to sit in a dot directory and are no
 *  graph, and a case's notes sit beside its repositories as files. */
export function repositoriesIn(repos: string, graphCase: string): string[] {
	const dir = join(repos, graphCase);
	if (existsSync(join(dir, ".git"))) return [graphCase];

	return readdirSync(dir, { withFileTypes: true })
		.filter((entry) => entry.isDirectory() && !entry.name.startsWith("."))
		.map((entry) => `${graphCase}/${entry.name}`);
}

/** Settles once the build's process has exited, a stopped one too, so
 *  nothing writes into the directory after the run deletes it. */
function buildCase(
	binary: string,
	args: readonly string[],
	stopped: AbortSignal,
): Promise<void> {
	return new Promise((built, failed) => {
		const build = spawn(binary, args, {
			signal: stopped,
			stdio: ["ignore", "ignore", "pipe"],
		});
		let output = "";
		build.stderr.setEncoding("utf8").on("data", (chunk: string) => {
			output += chunk;
		});
		build.on("error", (error) => {
			output += error.message;
		});

		build.on("close", (code, signal) => {
			if (code === 0) return built();

			const ending = signal ?? `exit code ${code}`;
			failed(
				new Error(
					`${[binary, ...args].join(" ")} ended with ${ending}:\n${output}`,
				),
			);
		});
	});
}
