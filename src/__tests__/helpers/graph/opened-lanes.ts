import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
} from "../../../lib/graph/graph-constants.js";
import { columnsHiding } from "../graph-columns.js";
import { graphOf, TWO_COMMITS } from "../graph-commits.js";
import { GRAPH_LANES } from "../graph-layers.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";
import { StoredColumnWidths } from "./stored-column-widths.js";

export const ONE_LANE = LANE_WIDTH + 2 * COLUMN_PADDING_X;

export async function openLanes(
	host: GraphHost,
	lanes: number,
	widths: { graph?: number; ref?: number } = {},
): Promise<HTMLElement> {
	host.seedResponse(
		"get_commit_graph",
		graphOf(TWO_COMMITS, { max_columns: lanes }),
	);
	new StoredColumnWidths(host).set({ graph: ONE_LANE, ...widths });
	const { container } = openGraph({
		columnVisibility:
			widths.ref === undefined ? columnsHiding("ref") : columnsHiding(),
	});
	await repliesShown();

	return container;
}

export function lanesOffset(container: HTMLElement): number {
	const transform =
		container.querySelector(GRAPH_LANES)?.getAttribute("transform") ?? "";
	const offset = /translate\((-?[\d.]+),/.exec(transform)?.[1];
	if (offset === undefined) {
		throw new Error(`no lanes offset in "${transform}"`);
	}

	return Number(offset);
}
