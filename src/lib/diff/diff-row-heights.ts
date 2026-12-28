import { BAR_HEIGHT } from "../chrome-heights.js";
import { type RowMetrics, rowHeightFor } from "../row-metrics.js";
import type { DiffRow, DiffRowModel } from "./diff-rows.js";

/** The header's own CSS takes its height from the `--diff-hunk-header-height`
 *  the diff sets to this. */
export const HUNK_HEADER_HEIGHT = BAR_HEIGHT;

interface CodeSetting {
	readonly metrics: RowMetrics;
	readonly availableColumns: number;
	readonly wrap: boolean;
}

export interface RowSetting extends CodeSetting {
	readonly composerHeight: number;
}

/** Each comment group has a key tied to its anchor so changes to the cards
 *  leave the measured row mounted. */
export function rowHeights(
	model: DiffRowModel,
	setting: RowSetting,
): (number | string)[] {
	return model.rows.map((row) => heightOf(row, setting));
}

function heightOf(row: DiffRow, setting: RowSetting): number | string {
	switch (row.kind) {
		case "line":
			return codeHeight(row.columns, setting);
		case "pair":
			return codeHeight(Math.max(row.leftColumns, row.rightColumns), setting);
		case "comment":
			return row.key;
		case "composer":
			return setting.composerHeight;
		case "hunk-header":
			return HUNK_HEADER_HEIGHT;
	}
}

function codeHeight(
	columns: number,
	{ metrics, availableColumns, wrap }: CodeSetting,
): number {
	return wrap
		? rowHeightFor(
				{ contentChars: columns, availableChars: availableColumns },
				metrics,
			)
		: metrics.lineHeightPx;
}
