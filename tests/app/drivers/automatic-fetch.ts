import { type RepoSpec, setup } from "../harness/index.js";
import type { AppDriver } from "./index.js";

const FETCH_INTERVAL_MS = 60_000;

const REPOSITORY_READS = [
	"refresh_commit_graph",
	"get_status",
	"get_dirty_counts",
	"get_wip_diff_stats",
	"list_stashes",
] as const;

/** Opens the repository of `steps` and leaves the window, which holds its
 *  automatic fetches until the user returns. */
export async function openedAway(steps: RepoSpec["steps"]): Promise<AppDriver> {
	const app = await setup({
		fetchIntervalMs: FETCH_INTERVAL_MS,
		repo: { steps },
	});
	await app.repo.open();
	await leaveWindow(app);

	return app;
}

/** Returns to the window with a fetch overdue, and leaves again once the fetch
 *  is sent, so the application can settle without another one falling due. */
export async function fetchOnReturn(app: AppDriver): Promise<void> {
	app.advanceBy(FETCH_INTERVAL_MS);
	app.window.focus();
	await app.events.windowFocusChanged(true);
	await app.untilSent("git_fetch_background", 1);

	await leaveWindow(app);
}

/** How many times each part of the repository has been read. */
export function repositoryReads(app: AppDriver): Record<string, number> {
	return Object.fromEntries(
		REPOSITORY_READS.map((command) => [command, app.count(command)]),
	);
}

async function leaveWindow(app: AppDriver): Promise<void> {
	app.window.blur();
	await app.events.windowFocusChanged(false);
	await app.settled();
}
