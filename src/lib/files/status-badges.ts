import type { Change } from "../command-replies.js";
import BADGES from "./status-badges.json";

interface StatusBadge {
	readonly letter: string;
	readonly color: string;
	readonly title: string;
}

// The terminal app's tests read the same table, so both apps mark a status alike.
export const STATUS_BADGES: Record<Change, StatusBadge> = BADGES;
