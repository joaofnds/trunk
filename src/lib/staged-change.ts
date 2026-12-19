import { safeInvoke } from "./invoke.js";
import type { FileDiff } from "./types.js";

/** What takes HEAD's version of the file at `path` to the index's, line for
 *  line, or null where the index holds the file as HEAD does. */
export async function stagedChangeOf(
	repo: string,
	path: string,
): Promise<FileDiff | null> {
	const [change] = await safeInvoke<FileDiff[]>("diff_staged", {
		path: repo,
		filePath: path,
		options: { contextLines: 0, ignoreWhitespace: false, showFullFile: false },
	});
	return change ?? null;
}
