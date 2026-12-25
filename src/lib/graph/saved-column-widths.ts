import {
	finishBeforeUpdate,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { savedRecord } from "../settings/saved-values.js";
import { WorkQueue } from "../work-queue.js";
import {
	type ColumnFloors,
	type ColumnWidths,
	isSizedColumn,
	type WidthsByColumn,
} from "./column-widths.js";

// A graph mounting right after a drag would otherwise miss the width it saved.
const layouts = new WorkQueue();

/** A column whose saved width is unusable is left out, so it fits its content. */
export function loadUserWidths(
	repoPath: string,
	floors: ColumnFloors,
): Promise<Partial<ColumnWidths>> {
	return layouts.run(async () => {
		const saved = await readPreference(userWidthsKey(repoPath));

		const widths: WidthsByColumn = {};
		for (const [column, value] of Object.entries(savedRecord(saved))) {
			if (!isSizedColumn(column) || !isUsableWidth(value)) continue;

			widths[column] = Math.max(floors[column], Math.round(value));
		}

		return widths;
	});
}

export function saveUserWidths(
	repoPath: string,
	widths: Partial<ColumnWidths>,
): Promise<void> {
	const snapshot = { ...widths };

	return finishBeforeUpdate(
		layouts.run(() => savePreference(userWidthsKey(repoPath), snapshot)),
	);
}

function userWidthsKey(repoPath: string): string {
	return `column_user_widths:${repoPath}`;
}

function isUsableWidth(value: unknown): value is number {
	return typeof value === "number" && Number.isFinite(value) && value > 0;
}
