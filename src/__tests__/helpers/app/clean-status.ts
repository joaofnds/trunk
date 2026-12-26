import type { WorkingTreeStatus } from "../../../lib/command-replies.js";

export const CLEAN: WorkingTreeStatus = {
	unstaged: [],
	staged: [],
	conflicted: [],
};
