import type { MergeRegion, MergeSides } from "../../../lib/command-replies.js";
import { conflictRegion, mergedRegion } from "../factories.js";

export function sidesOf(...regions: readonly MergeRegion[]): MergeSides {
	return {
		regions,
		revision: "snapshot",
		base_oid: null,
		current_label: null,
		incoming_label: null,
	};
}

export const THREE_LINES = sidesOf(
	mergedRegion("first"),
	conflictRegion(
		["ours one", "ours two", "ours three"],
		["theirs one", "theirs two", "theirs three"],
	),
	mergedRegion("last", ""),
);
export const THREE_CURRENT = "first\nours one\nours two\nours three\nlast\n";
export const THREE_INCOMING =
	"first\ntheirs one\ntheirs two\ntheirs three\nlast\n";
