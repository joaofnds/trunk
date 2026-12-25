import type { Change } from "../command-replies.js";

/** How many uncommitted files hold each kind of change. */
export interface WipStats {
	readonly modified: number;
	readonly new: number;
	readonly deleted: number;
	readonly renamed: number;
	readonly typechange: number;
	readonly conflicted: number;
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
