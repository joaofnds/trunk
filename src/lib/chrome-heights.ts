/** Mirrors `--u` in tokens.css. Virtualized surfaces compute their offsets
 *  before layout, so they cannot read the custom property. */
export const UNIT = 4;

/** Mirrors `--bar-h`. */
export const BAR_HEIGHT = 7 * UNIT;

/** Mirrors `--row-h`. */
export const ROW_HEIGHT = 7 * UNIT;

/** Mirrors `--control-sm-h`. */
export const CONTROL_SM_HEIGHT = 5 * UNIT;

const INDENT = 4 * UNIT;

export function treeIndent(depth: number): string {
	return `${2 * UNIT + depth * INDENT}px`;
}
