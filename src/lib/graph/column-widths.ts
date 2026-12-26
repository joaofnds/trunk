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

export const MESSAGE_FLOOR = 180;

export function messageReserve(visible: ColumnVisibility): number {
	return visible.message ? MESSAGE_FLOOR : 0;
}

export function tableMinWidth(
	widths: ColumnWidths,
	visible: ColumnVisibility,
): number {
	let width = messageReserve(visible);
	for (const column of SIZED_COLUMNS) {
		if (visible[column]) width += widths[column];
	}

	return width;
}
