import type { TestProject } from "vitest/node";
import { HOME_PREFIX } from "../app/harness/host-client.js";
import { hostBinary } from "../app/harness/host-environment.js";
import { RunFolder } from "../app/harness/run-folder.js";
import { clearDifferences } from "./baseline.js";
import { fixturesBinary } from "./fixture-builds.js";
import { origin, serve } from "./server.js";
import { runUsersGitOnce } from "./users-git.js";

declare module "vitest" {
	interface ProvidedContext {
		readonly pageOrigin: string;
	}
}

/** Once per run, before any file: two files clearing at their own start would
 *  each delete what the other had already written, every file's pages load
 *  from the one server started here, and the first git of the run would spend its
 *  capture's time. */
export async function setup(
	project: TestProject,
): Promise<() => Promise<void>> {
	clearDifferences();
	const run = RunFolder.create();
	process.env[HOME_PREFIX] = run.homePrefix;
	process.env.TRUNK_APP_HOST = run.ownCopyOf(hostBinary());
	process.env.TRUNK_FIXTURES = run.ownCopyOf(fixturesBinary());
	const [server] = await Promise.all([serve(), runUsersGitOnce()]);
	project.provide("pageOrigin", origin(server));

	return async () => {
		await new Promise<void>((resolve) => {
			server.close(() => resolve());
		});
		await run.remove();
	};
}
