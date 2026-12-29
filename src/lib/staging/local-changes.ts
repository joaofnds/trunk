import type { FileDiff } from "../command-replies.js";
import { type FileKey, gitPathArgument } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";

/** Null where the working tree holds the file as the index does. */
export function unstagedChangeOf({
	repo,
	path,
}: {
	readonly repo: string;
	readonly path: FileKey;
}): Promise<FileDiff | null> {
	return safeInvoke("diff_unstaged", {
		path: repo,
		filePath: gitPathArgument(path),
		options: { contextLines: 0, ignoreWhitespace: false, showFullFile: false },
	});
}
