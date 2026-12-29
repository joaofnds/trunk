import type { MergeRegion } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import { buildOffsets } from "../virtual-window.js";
import { conflictScroll, placesOf } from "./merge-conflict-scroll.js";
import { contextScroll } from "./merge-context-scroll.js";
import {
	type MergeScrollLayout,
	type RegionScroll,
	RegionSource,
} from "./merge-region-scroll.js";
import { regionAt } from "./merge-scroll.js";
import type { SideRows } from "./merge-side-rows.js";
import type { TakenLines } from "./taken-lines.js";

/** A pick only changes conflict geometry. Reuse folded/wrapped context until
 *  the source rows or Output width change. */
export function mergeScrollLayouts(
	model: SideRows,
	regions: readonly MergeRegion[],
	columns: number,
): (taken: TakenLines) => MergeScrollLayout {
	const layouts = regions.map((region, index) => {
		const source = new RegionSource(model, index);
		if (region.type === "conflict") {
			return (taken: TakenLines) =>
				conflictScroll(source, placesOf(region, index, taken, columns));
		}

		const fixed = contextScroll(source, region.mergedLines, columns);

		return () => fixed;
	});
	return (taken) =>
		joined(
			model.regionTops,
			layouts.map((layout) => layout(taken)),
		);
}

function joined(
	source: readonly number[],
	maps: readonly RegionScroll[],
): MergeScrollLayout {
	const output = buildOffsets(maps.map((map) => map.height));
	return {
		toOutput(side, y) {
			const region = regionAt(source, y);
			const within = y - itemAt(source, region);

			return (
				itemAt(output, region) +
				(maps[region]?.toOutput(side, within) ?? within)
			);
		},
		toSide(y) {
			const region = regionAt(output, y);
			const within = y - itemAt(output, region);

			return itemAt(source, region) + (maps[region]?.toSide(within) ?? within);
		},
	};
}
