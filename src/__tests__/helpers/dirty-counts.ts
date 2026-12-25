import type { DirtyCounts } from "../../lib/command-replies.js";

/** The counts of a working tree with nothing changed. */
export const CLEAN: DirtyCounts = {
	staged: 0,
	unstaged: 0,
	conflicted: 0,
	modified: 0,
	new: 0,
	deleted: 0,
	renamed: 0,
	typechange: 0,
};
