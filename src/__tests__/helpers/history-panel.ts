import { render } from "@testing-library/svelte";
import FileHistoryPanel from "../../components/history/FileHistoryPanel.svelte";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import { clockContext } from "./clock-context.js";

/** Draws the history `visit` is on, and answers the commits the reader then
 *  asks to see in the graph. */
export function showHistory(
	visit: FileHistoryVisit,
	uncommittedLabel: string | null = null,
): readonly string[] {
	const inGraph: string[] = [];
	render(FileHistoryPanel, {
		props: {
			visit,
			uncommittedLabel,
			onshowcommit: (commit) => inGraph.push(commit),
		},
		context: clockContext(),
	});

	return inGraph;
}
