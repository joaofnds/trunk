import {
	type Preference,
	repositoryPreference,
} from "../settings/preferences.js";
import { savedBoolean, savedRecord } from "../settings/saved-values.js";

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

export function columnVisibilityPreference(
	repoPath: string,
): Preference<ColumnVisibility> {
	return repositoryPreference(
		{ key: "column_visibility", repoPath },
		savedColumnVisibility,
	);
}

/** A column added since the user last chose shows. The message always does,
 *  since no control could show it again. */
function savedColumnVisibility(saved: unknown): ColumnVisibility {
	const columns = savedRecord(saved);

	return {
		ref: savedBoolean(columns.ref, { fallback: true }),
		graph: savedBoolean(columns.graph, { fallback: true }),
		message: true,
		diff: savedBoolean(columns.diff, { fallback: true }),
		author: savedBoolean(columns.author, { fallback: true }),
		date: savedBoolean(columns.date, { fallback: true }),
		sha: savedBoolean(columns.sha, { fallback: true }),
	};
}
