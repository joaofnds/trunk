import type { FileStatusType } from "../command-replies.js";
import type { WipStats } from "../types.js";
import BADGES from "./status-badges.json";

export interface StatusBadge {
	readonly letter: string;
	readonly color: string;
	readonly title: string;
}

// The terminal app's tests read the same table, so both apps mark a status alike.
export const STATUS_BADGES: Record<FileStatusType, StatusBadge> = BADGES;

// Display order for the WIP-row badges, pairing each WipStats count with its
// status type. Ordered most-common-first for readability — note this is the
// reverse of the bucket priority in the Rust get_dirty_counts (which ranks
// Conflicted highest and Modified lowest).
export const WIP_BADGE_ORDER: {
	key: keyof WipStats;
	status: FileStatusType;
}[] = [
	{ key: "modified", status: "Modified" },
	{ key: "new", status: "New" },
	{ key: "deleted", status: "Deleted" },
	{ key: "renamed", status: "Renamed" },
	{ key: "typechange", status: "Typechange" },
	{ key: "conflicted", status: "Conflicted" },
];
