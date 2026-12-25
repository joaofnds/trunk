import type { WorkingTreeStatus } from "../../lib/command-replies.js";

/** The status of a working tree with nothing changed. */
export const CLEAN: WorkingTreeStatus = {
	unstaged: [],
	staged: [],
	conflicted: [],
};
