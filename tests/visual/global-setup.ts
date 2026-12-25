import type { TestProject } from "vitest/node";
import { clearDifferences } from "./baseline.js";
import { origin, serve } from "./server.js";
import { runUsersGitOnce } from "./users-git.js";

declare module "vitest" {
	interface ProvidedContext {
		/** Where the run's one server serves the pages. */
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
	const [server] = await Promise.all([serve(), runUsersGitOnce()]);
	project.provide("pageOrigin", origin(server));

	return () =>
		new Promise((resolve) => {
			server.close(() => resolve());
		});
}
