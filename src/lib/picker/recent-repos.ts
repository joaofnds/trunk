import {
	finishBeforeUpdate,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { savedEntries, savedRecord } from "../settings/saved-values.js";
import { WorkQueue } from "../work-queue.js";

export interface RecentRepo {
	name: string;
	path: string;
}

export const RECENT_REPOS_KEY = "recent_repos";

// Two repositories opened together would otherwise both read the list before
// either is on it, and the later save would drop the other.
const changes = new WorkQueue();
finishBeforeUpdate(() => changes.settled());

/** The repositories the user opened, the last one first. */
export async function getRecentRepos(): Promise<RecentRepo[]> {
	const saved = await readPreference(RECENT_REPOS_KEY);

	return savedEntries(saved).flatMap(readRecentRepo);
}

export function addRecentRepo(repo: RecentRepo): Promise<void> {
	return changeRecentRepos((repos) => [
		repo,
		...repos.filter(({ path }) => path !== repo.path),
	]);
}

export function removeRecentRepo(removed: string): Promise<void> {
	return changeRecentRepos((repos) =>
		repos.filter(({ path }) => path !== removed),
	);
}

function changeRecentRepos(
	change: (repos: RecentRepo[]) => RecentRepo[],
): Promise<void> {
	return changes.run(async () => {
		await savePreference(RECENT_REPOS_KEY, change(await getRecentRepos()));
	});
}

function readRecentRepo(entry: unknown): RecentRepo[] {
	const { name, path } = savedRecord(entry);
	if (typeof name !== "string" || typeof path !== "string") return [];

	return [{ name, path }];
}
