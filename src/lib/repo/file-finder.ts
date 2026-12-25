import type { TrackedFile } from "../command-replies.js";
import { createPathFilter } from "../files/path-filter.js";

export type FinderPurpose = "comment" | "history";

export function createFileFinder(files: readonly TrackedFile[]) {
	const sorted = files.toSorted((a, b) => a.path.localeCompare(b.path));
	const changed = createPathFilter(sorted.filter((file) => file.changed));
	const unchanged = createPathFilter(sorted.filter((file) => !file.changed));

	return (query: string) => [...changed(query), ...unchanged(query)];
}
