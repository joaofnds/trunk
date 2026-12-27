import { type RepoSpec, setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";
import type { AppDriver } from "./index.js";

const FETCH_INTERVAL_MS = 60_000;

const REPOSITORY_READS = [
	"refresh_commit_graph",
	"get_status",
	"get_wip_diff_stats",
	"list_stashes",
] as const;

/** Leaves the window to settle, since a fetch would fall due while it is in front,
 *  and comes back once every command is answered. */
export async function openedInFront(
	steps: RepoSpec["steps"],
): Promise<AppDriver> {
	const app = await setup({
		fetchIntervalMs: FETCH_INTERVAL_MS,
		repo: { steps },
	});
	await app.repo.open();
	await leaveWindow(app);
	await returnToWindow(app);

	return app;
}

/** Leaves the window once the fetch is sent, so the application can settle
 *  without another one falling due. */
export async function fetchFallsDue(app: AppDriver): Promise<void> {
	app.advanceBy(FETCH_INTERVAL_MS);
	await app.untilSent("git_fetch_background", 1);

	await leaveWindow(app);
}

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

async function returnToWindow(app: AppDriver): Promise<void> {
	const away = repositoryReads(app);
	app.window.focus();
	await app.events.windowFocusChanged(true);

	await waitFor("the repository to be read again on the return", () =>
		REPOSITORY_READS.every(
			(command) => app.count(command) > (away[command] ?? 0),
		),
	);
	await waitFor(
		"the reads of the return to be answered",
		() => app.answeredEverything,
	);
}
