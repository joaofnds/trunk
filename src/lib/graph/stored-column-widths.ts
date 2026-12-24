import { isSavedRecord, savedRecord } from "../settings/saved-values.js";
import {
	type ColumnFloors,
	type ColumnWidths,
	DEFAULT_WIDTHS,
	isSizedColumn,
	SIZED_COLUMNS,
	type WidthsByColumn,
} from "./column-widths.js";

/**
 * The widths every repository shared before they were stored per repository
 * (`column_widths`), made safe to lay out with. A width that is not a usable
 * number would make every drag of its column give NaN and save it, so the column
 * could never be dragged back. A large width is usable, since it is the user's to
 * choose, and is kept as stored, since loading it rounds it and holds it to its
 * floor.
 */
export function sanitizeLegacyColumnWidths(stored: unknown): ColumnWidths {
	const record = savedRecord(stored);
	const widths = { ...DEFAULT_WIDTHS };

	for (const column of SIZED_COLUMNS) {
		const value = record[column];
		if (isUsableWidth(value)) widths[column] = value;
	}

	return widths;
}

/**
 * A repository's stored user widths, made safe to lay out with, or undefined
 * when what is stored is not a record of them. A column whose stored width is
 * unusable is left out, so it fits its content rather than taking a default.
 */
export function sanitizeUserWidths(
	stored: unknown,
	floors: ColumnFloors,
): Partial<ColumnWidths> | undefined {
	if (!isSavedRecord(stored)) return undefined;

	const widths: WidthsByColumn = {};
	for (const [column, value] of Object.entries(stored)) {
		if (!isSizedColumn(column) || !isUsableWidth(value)) continue;
		widths[column] = storedWidth(value, floors[column]);
	}

	return widths;
}

function isUsableWidth(value: unknown): value is number {
	return typeof value === "number" && Number.isFinite(value) && value > 0;
}

function storedWidth(value: number, floor: number): number {
	return Math.max(floor, Math.round(value));
}
