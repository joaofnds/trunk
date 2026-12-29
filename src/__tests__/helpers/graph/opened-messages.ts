import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
} from "../../../lib/graph/graph-constants.js";
import { hideColumns } from "../graph-columns.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";
import { commitsSaying, layOutSummaries } from "./message-panning.js";
import { StoredColumnWidths } from "./stored-column-widths.js";

export const ONE_LANE = LANE_WIDTH + 2 * COLUMN_PADDING_X;

export function showOneLaneBeforeMessage(host: GraphHost) {
	new StoredColumnWidths(host).set({ graph: ONE_LANE });
	hideColumns(host, "ref");
}

export async function openMessages(
	host: GraphHost,
	...summaries: readonly string[]
): Promise<HTMLElement> {
	host.seedCommits(commitsSaying(summaries));
	const { container } = openGraph();
	await repliesShown();
	layOutSummaries(container);

	return container;
}
