import type { CommitDetail, FileDiff, FileStatus } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { ContentMode } from "../files/diff-modes.js";
import type { FileKey } from "../files/file-status.js";
import type { ComparePair } from "../graph/compare-select.js";

/** What the diff panel draws, and how the read behind it stands. */
export interface PanelDiff {
	readonly kind: PanelDiffKind;
	readonly path: FileKey | null;
	readonly file: FileDiff | null;
	/** Known before the file's lines are read. */
	readonly listed: FileStatus | null;
	/** What `file` was read as, or null while it holds none. */
	readonly mode: ContentMode | null;
	readonly commitDetail: CommitDetail | null;
	readonly comparison: ComparePair | null;
	readonly emptyCommit: boolean;
	readonly loading: boolean;
	readonly error: string | null;
	/** The window already speaks of another commit, so what a stale diff leaves
	 *  up comes down as well: a rendered file, an empty commit's sign and a
	 *  failure to load. */
	readonly superseded: boolean;
	/** Null where a hunk cannot unfold the lines around it. */
	readonly fullFile: ((path: FileKey) => Promise<FileDiff | null>) | null;
	retry(): void;
}
