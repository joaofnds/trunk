import { readPreference, updatePreference } from "../settings/preferences.js";
import { savedEntries, savedRecord } from "../settings/saved-values.js";

export interface RecentRepo {
	readonly name: string;
	readonly path: string;
}

export const RECENT_REPOS_KEY = "recent_repos";

/** The repositories the user opened, the last one first. */
export async function getRecentRepos(): Promise<RecentRepo[]> {
	const saved = await readPreference(RECENT_REPOS_KEY);
	return recentRepos(saved);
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
	change: (repos: readonly RecentRepo[]) => readonly RecentRepo[],
): Promise<void> {
	return updatePreference(RECENT_REPOS_KEY, (saved) =>
		change(recentRepos(saved)),
	);
}

function recentRepos(saved: unknown): RecentRepo[] {
	return savedEntries(saved).flatMap(readRecentRepo);
}

function readRecentRepo(entry: unknown): RecentRepo[] {
	const { name, path } = savedRecord(entry);
	if (typeof name !== "string" || typeof path !== "string") return [];

	return [{ name, path }];
}
