import type { RefLabel } from "../../../lib/command-replies.js";

export function branchLabel(
	name: string,
	colorIndex: number,
	{ isHead } = { isHead: false },
): RefLabel {
	return {
		name: `refs/heads/${name}`,
		short_name: name,
		ref_type: "LocalBranch",
		is_head: isHead,
		color_index: colorIndex,
	};
}
