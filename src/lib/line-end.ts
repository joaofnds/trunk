/** The fewest columns a line's break mark spans, wider than any window shows. */
const WIDER_THAN_ANY_WINDOW = 2000;

/** The tab stop that carries a line's break mark from the end of its text to
 *  the right edge of a code area whose widest line spans `columns`: past that
 *  line, and never short of a window wider than every line. */
export function lineEndTabStop(columns: number): number {
	return Math.max(WIDER_THAN_ANY_WINDOW, columns + 1);
}
