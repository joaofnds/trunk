import { matchRecents } from "../../../lib/picker/recent-filter.js";

interface Repo {
	readonly path: string;
}

export function matchedPaths(repos: readonly Repo[], query: string): string[] {
	return matchRecents(repos, (repo) => repo.path, query).map(
		({ repo }) => repo.path,
	);
}
