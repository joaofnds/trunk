import { readPreference, savePreference } from "./preferences.js";

export interface RecentRepo {
	name: string;
	path: string;
}

export const RECENT_REPOS_KEY = "recent_repos";

/** The repositories the user opened, the last one first. */
export async function getRecentRepos(): Promise<RecentRepo[]> {
	const saved = await readPreference(RECENT_REPOS_KEY);

	return Array.isArray(saved) ? saved.filter(isRecentRepo) : [];
}

export async function addRecentRepo(repo: RecentRepo): Promise<void> {
	const others = (await getRecentRepos()).filter(
		({ path }) => path !== repo.path,
	);
	await savePreference(RECENT_REPOS_KEY, [repo, ...others]);
}

export async function removeRecentRepo(removed: string): Promise<void> {
	const kept = (await getRecentRepos()).filter(({ path }) => path !== removed);
	await savePreference(RECENT_REPOS_KEY, kept);
}

function isRecentRepo(entry: unknown): entry is RecentRepo {
	return (
		typeof entry === "object" &&
		entry !== null &&
		"name" in entry &&
		typeof entry.name === "string" &&
		"path" in entry &&
		typeof entry.path === "string"
	);
}
