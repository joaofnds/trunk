import type { ReviewCommit } from "../../lib/command-replies.js";

export function aReviewCommit(
	overrides: Partial<ReviewCommit> & Pick<ReviewCommit, "oid">,
): ReviewCommit {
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
