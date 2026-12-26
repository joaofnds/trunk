import type { ShownFile } from "../files/shown-file.js";
import type { LineAuthor } from "./line-author.js";

/** Where the diff of one version of a file leads in its history. */
export interface DiffHistory {
	showLastChange(author: LineAuthor, shown: ShownFile): void;
	showBeforeChange(author: LineAuthor, shown: ShownFile): void;
	toggle(shown: ShownFile): void;
	shows(shown: ShownFile): boolean;
}
