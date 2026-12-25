import type { Change, FileStatus } from "../command-replies.js";
import { type FileKey, fileKey } from "../files/file-status.js";

/** How many uncommitted files hold each kind of change. */
export interface WipStats {
	readonly modified: number;
	readonly new: number;
	readonly deleted: number;
	readonly renamed: number;
	readonly typechange: number;
	readonly conflicted: number;
}

/** What a file staged and then changed again is counted as, the first of these it
 *  is on either side. */
const COUNTED_AS: readonly Change[] = [
	"Conflicted",
	"New",
	"Deleted",
	"Renamed",
	"Typechange",
	"Modified",
];

/** Counts each of `files` once, one that two sections list included. */
export function wipStatsOf(files: readonly FileStatus[]): WipStats {
	const changes = new Map<FileKey, Change>();
	for (const file of files) {
		const key = fileKey(file);
		const counted = changes.get(key);
		changes.set(
			key,
			counted === undefined ? file.status : countedChange(counted, file.status),
		);
	}

	const count = (change: Change) =>
		Array.from(changes.values()).filter((held) => held === change).length;

	return {
		modified: count("Modified"),
		new: count("New"),
		deleted: count("Deleted"),
		renamed: count("Renamed"),
		typechange: count("Typechange"),
		conflicted: count("Conflicted"),
	};
}

function countedChange(one: Change, other: Change): Change {
	return COUNTED_AS.indexOf(one) < COUNTED_AS.indexOf(other) ? one : other;
}

/** Most common first. */
export const WIP_BADGE_ORDER: readonly {
	readonly key: keyof WipStats;
	readonly status: Change;
}[] = [
	{ key: "modified", status: "Modified" },
	{ key: "new", status: "New" },
	{ key: "deleted", status: "Deleted" },
	{ key: "renamed", status: "Renamed" },
	{ key: "typechange", status: "Typechange" },
	{ key: "conflicted", status: "Conflicted" },
];
