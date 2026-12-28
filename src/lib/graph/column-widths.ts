import type { ColumnVisibility } from "./column-visibility.js";
import { COLUMN_PADDING_X, LANE_WIDTH } from "./graph-constants.js";

export const SIZED_COLUMNS = [
	"ref",
	"graph",
	"diff",
	"author",
	"date",
	"sha",
] as const;

export type SizedColumn = (typeof SIZED_COLUMNS)[number];

export type ColumnWidths = Readonly<Record<SizedColumn, number>>;

export type WidthsByColumn = Partial<Record<SizedColumn, number>>;

export const DEFAULT_WIDTHS: ColumnWidths = {
	ref: 120,
	graph: LANE_WIDTH + 2 * COLUMN_PADDING_X,
	diff: 96,
	author: 60,
	date: 40,
	sha: 50,
};

export function isSizedColumn(name: unknown): name is SizedColumn {
	return typeof name === "string" && Object.hasOwn(DEFAULT_WIDTHS, name);
}

export const MESSAGE_FLOOR = 148;

export function tableMinWidth(
	widths: ColumnWidths,
	visible: ColumnVisibility,
): number {
	return sizedTotal(widths, visible) + (visible.message ? MESSAGE_FLOOR : 0);
}

export function sizedTotal(
	widths: ColumnWidths,
	visible: ColumnVisibility,
): number {
	return SIZED_COLUMNS.filter((column) => visible[column]).reduce(
		(sum, column) => sum + widths[column],
		0,
	);
}
