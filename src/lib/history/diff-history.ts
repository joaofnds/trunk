import type { ShownFile, ShownLines } from "../files/shown-file.js";
import type { LineAuthor } from "./line-author.js";

export interface DiffHistory {
	/** Null where the diff offers no history of selected lines. */
	readonly showLines: ((shown: ShownLines) => void) | null;
	showLastChange(author: LineAuthor, shown: ShownFile): void;
	showBeforeChange(author: LineAuthor, shown: ShownFile): void;
	toggle(shown: ShownFile): void;
	shows(shown: ShownFile): boolean;
}
