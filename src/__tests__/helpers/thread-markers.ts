import { lineOf } from "./diff-lines.js";

/** The count of the threads starting on a line, or null where none does. */
export function markerOn(text: string): HTMLElement | null {
	return lineOf(text).querySelector<HTMLElement>(".thread-marker");
}

/** The column beside a line's numbers that the counts sit in. */
export function markerColumnOn(text: string): HTMLElement | null {
	return lineOf(text).querySelector<HTMLElement>(".thread-marker-cell");
}
