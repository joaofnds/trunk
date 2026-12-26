import type { MergeRegion } from "../../../lib/command-replies.js";
import {
	buildMergeSideRows,
	type SideRows,
	type SideRowsView,
} from "../../../lib/merge/merge-side-rows.js";

export function sideRowsOf(
	regions: readonly MergeRegion[],
	view: Partial<SideRowsView> = {},
): SideRows {
	return buildMergeSideRows(regions, {
		context: null,
		expanded: new Set(),
		wrapColumns: 0,
		measured: new Map(),
		conflictPartners: undefined,
		...view,
	});
}
