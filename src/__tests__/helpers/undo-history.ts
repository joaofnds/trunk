import type { CommitToUndo, DeletedBranch } from "../../lib/command-replies.js";
import {
	type RedoEntry,
	takeDeletion,
	takeRedo,
} from "../../lib/refs/undo-redo.svelte.js";
import { aBranchName } from "./git-names.js";

export const TO_UNDO: CommitToUndo = { summary: "Add the parser" };

export function emptyUndoHistory(repoPath: string) {
	while (takeDeletion(repoPath) !== null);
	while (takeRedo(repoPath) !== null);
}

export function aDeletedBranch(
	name: string,
	headOid: string | null = "head",
): DeletedBranch {
	return {
		deletion: 1,
		name: aBranchName(name),
		tip: `tip-of-${name}`,
		head_oid: headOid,
	};
}

export function aRedoEntry(name: string): RedoEntry {
	return {
		kind: "commit",
		undone: TO_UNDO,
		undoneOid: name,
		headOid: "head",
	};
}
