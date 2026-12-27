import type { FileKey } from "../files/file-status.js";
import type {
	StagingActionCompletion,
	StagingSide,
} from "../staging/working-tree-file.js";

export interface DiffWorkingTree {
	/** Counts the times its files may have changed on disk under the same
	 *  diff. */
	readonly changes: number;
	/** Counts the writes to the repository, whichever file they touched. */
	readonly writes: number;
	/** A commit moves what the index held into HEAD while the diff stays the
	 *  same, so what is read of the index is read again when this moves. */
	readonly headCommit: string | null;
	beginAction(path: FileKey, side: StagingSide): StagingActionCompletion;
}
