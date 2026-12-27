/**
 * Mirrors `--u` in tokens.css. Virtualized surfaces compute their offsets before layout, so
 * they cannot read the custom property.
 */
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
