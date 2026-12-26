import type { LoadedDiff } from "../../../lib/diff/loaded-diffs.js";
import { changedFile, hunkWith } from "../changed-file.js";

export function loadedFor(path: string, showFullFile = false): LoadedDiff {
	return {
		diff: changedFile([hunkWith("@@ -1 +1 @@", [])], path),
		options: { contextLines: 3, ignoreWhitespace: false, showFullFile },
	};
}
