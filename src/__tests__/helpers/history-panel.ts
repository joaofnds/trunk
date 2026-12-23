import { render } from "@testing-library/svelte";
import FileHistoryPanel from "../../components/history/FileHistoryPanel.svelte";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";

/** Draws the history `visit` is on, and answers the commits the reader then
 *  asks to see in the graph. */
export function showHistory(
	visit: FileHistoryVisit,
	uncommittedLabel: string | null = null,
): readonly string[] {
	const inGraph: string[] = [];
	render(FileHistoryPanel, {
		visit,
		uncommittedLabel,
		onshowcommit: (commit) => inGraph.push(commit),
	});

	return inGraph;
}
