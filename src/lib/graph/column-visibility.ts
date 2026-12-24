import { preference } from "../settings/preferences.js";
import { savedBoolean, savedRecord } from "../settings/saved-values.js";
import { SharedPreference } from "../settings/shared-preference.js";

/** The graph's columns, each shown or hidden. */
export interface ColumnVisibility {
	readonly ref: boolean;
	readonly graph: boolean;
	readonly message: boolean;
	readonly diff: boolean;
	readonly author: boolean;
	readonly date: boolean;
	readonly sha: boolean;
}

export const EVERY_COLUMN_SHOWN: ColumnVisibility = {
	ref: true,
	graph: true,
	message: true,
	diff: true,
	author: true,
	date: true,
	sha: true,
};

export const columnVisibilityPreference = new SharedPreference(
	EVERY_COLUMN_SHOWN,
	preference("column_visibility", savedColumnVisibility),
);

/** A column added since the user last chose shows. The message always does,
 *  since no control could show it again. */
function savedColumnVisibility(saved: unknown): ColumnVisibility {
	const columns = savedRecord(saved);

	return {
		ref: savedBoolean(columns.ref, true),
		graph: savedBoolean(columns.graph, true),
		message: true,
		diff: savedBoolean(columns.diff, true),
		author: savedBoolean(columns.author, true),
		date: savedBoolean(columns.date, true),
		sha: savedBoolean(columns.sha, true),
	};
}
