import type { DiffLine, FileDiff } from "../command-replies.js";

/** What a reader does with the lines chosen in a file shown whole. A set names
 *  lines by their places in the file's lines flattened out of its hunks. */
export interface FullFileCommands {
	comment(lines: ReadonlySet<number>): void;
	stretchComment(lines: ReadonlySet<number>): void;
	/** Opens the history of the lines, or null where they have none to open. */
	linesHistory(file: FileDiff, lines: readonly DiffLine[]): (() => void) | null;
}
