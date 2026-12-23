import { takeDeletion, takeRedo } from "../../lib/repo/undo-redo.svelte.js";

/** Uses up what the repository at `repoPath` could undo and redo, which every
 *  tab on it shares for as long as the window is open. */
export function emptyUndoHistory(repoPath: string) {
	while (takeDeletion(repoPath) !== null);
	while (takeRedo(repoPath) !== null);
}
