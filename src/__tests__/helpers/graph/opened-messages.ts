import type { ColumnVisibility } from "../../../lib/graph/column-visibility.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
} from "../../../lib/graph/graph-constants.js";
import type { LoadedPreference } from "../../../lib/settings/loaded-preference.svelte.js";
import { columnsHiding } from "../graph-columns.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";
import { commitsSaying, layOutSummaries } from "./message-panning.js";
import { StoredColumnWidths } from "./stored-column-widths.js";

export const ONE_LANE = LANE_WIDTH + 2 * COLUMN_PADDING_X;

export function showOneLaneBeforeMessage(host: GraphHost) {
	new StoredColumnWidths(host).set({ graph: ONE_LANE });

	return columnsHiding("ref");
}

export async function openMessages(
	host: GraphHost,
	columnVisibility: LoadedPreference<ColumnVisibility>,
	...summaries: readonly string[]
): Promise<HTMLElement> {
	host.seedCommits(commitsSaying(summaries));
	const { container } = openGraph({ columnVisibility });
	await repliesShown();
	layOutSummaries(container);

	return container;
}
