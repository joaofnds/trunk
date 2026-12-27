import type { FileDiff } from "../../../lib/command-replies.js";
import { added, changedFile, hunkOfLines } from "../changed-file.js";

export function hidingWhitespace(changes: number): FileDiff {
	return {
		...changedFile([hunkOfLines([added("shown", 1)])]),
		hidden_whitespace_changes: changes,
	};
}
