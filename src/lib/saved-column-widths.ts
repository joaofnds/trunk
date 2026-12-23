import {
	type ColumnFloors,
	type ColumnWidths,
	isSizedColumn,
	isUserWidthsRecord,
	sanitizeLegacyColumnWidths,
	sanitizeUserWidths,
} from "./column-widths.js";
import { RECENT_REPOS_KEY } from "./picker/recent-repos.js";
import {
	finishBeforeUpdate,
	readPreference,
	savePreference,
} from "./settings/preferences.js";
import { WorkQueue } from "./work-queue.js";

const COPIED_KEY = "column_user_widths_copied";

// Two saves made a moment apart, a drag's and then a double-click's, could
// otherwise land in either order and bring back the width the double-click gave
// up, and a graph mounting right after a drag would miss the width it saved.
const layouts = new WorkQueue();
finishBeforeUpdate(() => layouts.settled());

/**
 * The widths the user set in this repository, by column. A column missing from
 * it fits its content.
 */
export function loadUserWidths(
	repoPath: string,
	floors: ColumnFloors,
): Promise<Partial<ColumnWidths>> {
	return layouts.run(async () => {
		const saved = await readPreference(userWidthsKey(repoPath));

		return sanitizeUserWidths(saved, floors) ?? {};
	});
}

/** Replaces this repository's widths, leaving every other repository's alone. */
export function saveUserWidths(
	repoPath: string,
	widths: Partial<ColumnWidths>,
): Promise<void> {
	const snapshot = { ...widths };

	return layouts.run(() => savePreference(userWidthsKey(repoPath), snapshot));
}

/**
 * Gives each repository the user knows, unless it has widths of its own, the
 * widths once kept for every repository together. It runs to its end once.
 * Called at launch, before a graph can load, so every load queues behind it. The
 * old keys stay in the file, so an older version still finds them.
 */
export function copyLegacyUserWidthsOnce(): Promise<void> {
	return layouts.run(async () => {
		if ((await readPreference(COPIED_KEY)) === true) return;

		const widths = await legacyUserWidths();
		if (Object.keys(widths).length > 0) {
			for (const path of await knownRepositoryPaths()) {
				const own = await readPreference(userWidthsKey(path));
				if (isUserWidthsRecord(own)) continue;

				await savePreference(userWidthsKey(path), widths);
			}
		}

		await savePreference(COPIED_KEY, true);
	});
}

function userWidthsKey(repoPath: string): string {
	return `column_user_widths:${repoPath}`;
}

/** Each column named in `resized_columns` at its number in `column_widths`,
 *  which also held the widths columns were fitted to. */
async function legacyUserWidths(): Promise<Partial<ColumnWidths>> {
	const widths = sanitizeLegacyColumnWidths(
		await readPreference("column_widths"),
	);
	const resized = await readPreference("resized_columns");
	if (!Array.isArray(resized)) return {};

	const userWidths: Partial<ColumnWidths> = {};
	for (const column of resized.filter(isSizedColumn)) {
		userWidths[column] = widths[column];
	}

	return userWidths;
}

async function knownRepositoryPaths(): Promise<Set<string>> {
	const recent = savedPaths(await readPreference(RECENT_REPOS_KEY), "path");
	const open = savedPaths(await readPreference("open_tabs"), "repoPath");

	return new Set([...recent, ...open]);
}

/** Each string at `field` in a saved list of records. */
function savedPaths(list: unknown, field: "path" | "repoPath"): string[] {
	if (!Array.isArray(list)) return [];

	return list.flatMap((entry: unknown) => {
		if (typeof entry !== "object" || entry === null) return [];

		const path: unknown = Reflect.get(entry, field);
		return typeof path === "string" ? [path] : [];
	});
}
