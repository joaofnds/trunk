import type { FileAtCommit, FileHistories } from "./file-history.js";
import type { LineAuthor } from "./line-author.js";
import { lineBeforeChange } from "./line-before-change.js";
import type { FileVersion } from "./version-on-show.svelte.js";

/** The version of the file before the commit that last changed the credited
 *  line, at the line that stood there in its place. `before` is the file as the
 *  commit found it. Null where no change made it. */
export async function versionBefore(
	histories: FileHistories,
	author: LineAuthor,
	before: FileAtCommit,
): Promise<FileVersion | null> {
	const change = { commit: author.commit, path: author.sourcePath };
	const [page, hunks] = await Promise.all([
		histories.pageOf(before, 0),
		histories.hunksBetween(before.commit, change),
	]);
	const newest = page.changes[0];
	if (newest === undefined) return null;

	return {
		commit: newest.commit,
		path: newest.path,
		line: lineBeforeChange(hunks, author.sourceLine),
	};
}
