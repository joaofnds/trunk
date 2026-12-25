import { takeDeletion, takeRedo } from "../../lib/refs/undo-redo.svelte.js";

export function emptyUndoHistory(repoPath: string) {
	while (takeDeletion(repoPath) !== null);
	while (takeRedo(repoPath) !== null);
}
