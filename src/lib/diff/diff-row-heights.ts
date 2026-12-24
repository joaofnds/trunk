import { BAR_HEIGHT, UNIT } from "../chrome-heights.js";
import { type RowMetrics, rowHeightFor } from "../row-metrics.js";
import type { DiffRow, DiffRowModel } from "./diff-rows.js";

/** Heights the fixed row shapes declare rather than discover. Each row's own
 *  CSS sets its height from the matching custom property below, so the height
 *  function and the rendered row cannot disagree: a toolbar change that alters
 *  a row's height has to change this number. */
export const FIXED_ROW_HEIGHTS = {
	fileHeader: BAR_HEIGHT,
	hunkHeader: BAR_HEIGHT,
	binary: 8 * UNIT,
	/** The composer card and the row's padding around it. The card fills the
	 *  row, so its text area takes whatever the header and actions leave. */
	composer: 41 * UNIT,
} as const;

/** The custom properties the rows read, declared from the same numbers. */
export const FIXED_ROW_HEIGHT_VARS = {
	"--diff-file-header-height": `${FIXED_ROW_HEIGHTS.fileHeader}px`,
	"--diff-hunk-header-height": `${FIXED_ROW_HEIGHTS.hunkHeader}px`,
	"--diff-binary-row-height": `${FIXED_ROW_HEIGHTS.binary}px`,
	"--diff-composer-row-height": `${FIXED_ROW_HEIGHTS.composer}px`,
} as const;

/** How the code is set: its font, the columns a line has before it wraps, and
 *  whether it wraps at all. */
export interface CodeSetting {
	readonly metrics: RowMetrics;
	readonly availableColumns: number;
	readonly wrap: boolean;
}

/** Code and chrome have computed heights. Each comment group has a key tied
 *  to its anchor so changes to the cards leave the measured row mounted. */
export function rowHeights(
	model: DiffRowModel,
	setting: CodeSetting,
): (number | string)[] {
	return model.rows.map((row) => heightOf(row, setting));
}

function heightOf(row: DiffRow, setting: CodeSetting): number | string {
	switch (row.kind) {
		case "line":
			return codeHeight(row.columns, setting);
		case "pair":
			return codeHeight(Math.max(row.leftColumns, row.rightColumns), setting);
		case "comment":
			return row.key;
		case "composer":
			return FIXED_ROW_HEIGHTS.composer;
		case "file-header":
			return FIXED_ROW_HEIGHTS.fileHeader;
		case "hunk-header":
			return FIXED_ROW_HEIGHTS.hunkHeader;
		case "binary":
			return FIXED_ROW_HEIGHTS.binary;
	}
}

function codeHeight(
	columns: number,
	{ metrics, availableColumns, wrap }: CodeSetting,
): number {
	return wrap
		? rowHeightFor(columns, availableColumns, metrics)
		: metrics.lineHeightPx;
}
