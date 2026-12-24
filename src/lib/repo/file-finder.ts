import type { TrackedFile } from "../command-replies.js";
import { createPathFilter } from "../files/path-filter.js";

/** What picking a file in the finder opens: a comment on it, in a review, or
 *  its history. */
export type FinderPurpose = "comment" | "history";

/** The review picker groups changed files first, then ranks each group by query. */
export function createFileFinder(files: readonly TrackedFile[]) {
	const sorted = files.toSorted((a, b) => a.path.localeCompare(b.path));
	const changed = createPathFilter(sorted.filter((file) => file.changed));
	const unchanged = createPathFilter(sorted.filter((file) => !file.changed));

	return (query: string) => [...changed(query), ...unchanged(query)];
}
