import { columnsUpTo, TAB_SIZE } from "../display-columns.js";

export const MERGE_LINE_HEIGHT = 18;

const ONE_COLUMN_EACH = /^[^\t\u0080-\uFFFF]*$/;

/** How tall a line is when it wraps at a number of columns, or does not wrap
 *  for 0. */
export function mergeLineHeight(text: string, wrapColumns: number): number {
	if (wrapColumns <= 0) return MERGE_LINE_HEIGHT;

	const content = text.endsWith("\r") ? text.slice(0, -1) : text;
	const rows = ONE_COLUMN_EACH.test(content)
		? Math.ceil(content.length / wrapColumns)
		: rowsTaken(content, wrapColumns);
	return Math.max(1, rows) * MERGE_LINE_HEIGHT;
}

function rowsTaken(content: string, wrapColumns: number): number {
	let rows = 0;
	for (let at = 0; at < content.length; rows++) {
		const remaining = content.slice(at);
		const units = columnsUpTo(remaining, {
			limit: wrapColumns,
			tabSize: TAB_SIZE,
			invisibles: false,
		});
		at += units || String.fromCodePoint(remaining.codePointAt(0) ?? 0).length;
	}
	return rows;
}
