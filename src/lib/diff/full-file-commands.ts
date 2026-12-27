import type { DiffLine, FileDiff } from "../command-replies.js";

/** A set names lines by their places in the file's lines flattened out of its
 *  hunks. */
export interface FullFileCommands {
	comment(lines: ReadonlySet<number>): void;
	stretchComment(lines: ReadonlySet<number>): void;
	/** Null where the lines have no history to open. */
	linesHistory(file: FileDiff, lines: readonly DiffLine[]): (() => void) | null;
}
