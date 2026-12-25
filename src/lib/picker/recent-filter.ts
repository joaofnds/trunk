import { extendedMatch, Fzf, type FzfResultItem } from "fzf";
import { displayPositions } from "../files/path-filter.js";

interface RecentMatch<T> {
	readonly repo: T;
	readonly marks: readonly number[];
}

interface Shown<T> {
	readonly repo: T;
	readonly path: string;
	readonly lastSlash: number;
}

function nameOffset<T>({ item, start }: FzfResultItem<Shown<T>>): number {
	return start >= item.lastSlash
		? start - item.lastSlash
		: Number.MAX_SAFE_INTEGER;
}

export function matchRecents<T>(
	repos: readonly T[],
	shownPath: (repo: T) => string,
	query: string,
): RecentMatch<T>[] {
	if (query.trim() === "") return repos.map((repo) => ({ repo, marks: [] }));

	const shown = repos.map((repo): Shown<T> => {
		const path = shownPath(repo).replace(/\/+$/, "");
		return { repo, path, lastSlash: path.lastIndexOf("/") };
	});
	const finder = new Fzf(shown, {
		selector: (item) => item.path,
		match: extendedMatch,
		fuzzy: "v2",
		casing: "smart-case",
		normalize: true,
		sort: true,
		forward: false,
		tiebreakers: [(a, b) => nameOffset(a) - nameOffset(b)],
	});

	return finder.find(query).map(({ item, positions }) => ({
		repo: item.repo,
		marks: displayPositions(item.path, positions),
	}));
}
