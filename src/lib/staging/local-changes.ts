import type { FileDiff } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";

/** What takes the index's version of the file at `path` to the working tree's,
 *  line for line, or null where the working tree holds the file as the index
 *  does. */
export async function unstagedChangeOf({
	repo,
	path,
}: {
	readonly repo: string;
	readonly path: string;
}): Promise<FileDiff | null> {
	const files = await safeInvoke("diff_unstaged", {
		path: repo,
		filePath: path,
		options: { contextLines: 0, ignoreWhitespace: false, showFullFile: false },
	});
	return files.at(0) ?? null;
}
