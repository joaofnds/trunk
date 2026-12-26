/** The unit the chrome scale is built from. It mirrors `--u` in tokens.css, and
 *  src/tokens.css.test.ts fails if the two disagree.
 *
 *  Virtualized surfaces compute their offsets before layout, so they cannot read
 *  the custom property and take their multiple from here instead.
 *
 *  Not every length in the app is on this scale: the graph's dot radius and
 *  stroke widths are drawing values, and Tailwind's utility classes carry their
 *  own spacing and radius theme. What the guard covers is tokens.css's declared
 *  lengths and the constants here that mirror them. */
export const UNIT = 4;

/** An in-pane bar: a pane heading, a toolbar, a section header. Mirrors
 *  `--bar-h`. */
export const BAR_HEIGHT = 7 * UNIT;

/** A list row: a file, a directory, a branch, a commit. Mirrors `--row-h`. */
export const ROW_HEIGHT = 7 * UNIT;

/** A small control, such as a `size="sm"` button. Mirrors `--control-sm-h`. */
export const CONTROL_SM_HEIGHT = 5 * UNIT;

export function treeIndent(depth: number): string {
	return `${2 * UNIT + depth * 4 * UNIT}px`;
}
