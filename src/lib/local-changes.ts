import { safeInvoke } from "./invoke.js";
import type { FileDiff } from "./types.js";

/** What takes the index's version of the file at `path` to the working tree's,
 *  line for line, or null where the working tree holds the file as the index
 *  does. */
export async function unstagedChangeOf(
	repo: string,
	path: string,
): Promise<FileDiff | null> {
	const [change] = await safeInvoke<FileDiff[]>("diff_unstaged", {
		path: repo,
		filePath: path,
		options: { contextLines: 0, ignoreWhitespace: false, showFullFile: false },
	});
	return change ?? null;
}
