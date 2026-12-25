import type { SessionCommit } from "../../lib/command-replies.js";

export function aSessionCommit(
	overrides: Partial<SessionCommit> & Pick<SessionCommit, "oid">,
): SessionCommit {
	return {
		short_oid: overrides.oid.slice(0, 7),
		summary: "",
		is_snapshot: false,
		lane_ref: null,
		color_index: null,
		author_timestamp: null,
		exists: true,
		picked: true,
		...overrides,
	};
}
