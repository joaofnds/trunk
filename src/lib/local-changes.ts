import { safeInvoke } from "./invoke.js";
import type { FileDiff } from "./types.js";

/** What takes HEAD's version of the file at `path` to the index's, line for
 *  line, or null where the index holds the file as HEAD does. */
export function stagedChangeOf(
	repo: string,
	path: string,
): Promise<FileDiff | null> {
	return lineForLine("diff_staged", repo, path);
}

/** What takes the index's version of the file at `path` to the working tree's,
 *  line for line, or null where the working tree holds the file as the index
 *  does. */
export function unstagedChangeOf(
	repo: string,
	path: string,
): Promise<FileDiff | null> {
	return lineForLine("diff_unstaged", repo, path);
}

async function lineForLine(
	command: "diff_staged" | "diff_unstaged",
	repo: string,
	path: string,
): Promise<FileDiff | null> {
	const [change] = await safeInvoke<FileDiff[]>(command, {
		path: repo,
		filePath: path,
		options: { contextLines: 0, ignoreWhitespace: false, showFullFile: false },
	});
	return change ?? null;
}
