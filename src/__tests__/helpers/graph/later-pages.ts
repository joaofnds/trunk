import { screen } from "@testing-library/svelte";
import type { GraphResponse } from "../../../lib/command-replies.js";
import { graphOf, PAGE } from "../graph-commits.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import { recordScrolls } from "../scroll-recorder.js";
import type { GraphHost } from "./graph-host.js";
import { jumpTo } from "./graph-jump.js";
import { oidAt, pageFrom } from "./graph-pages.js";

export type OpenGraph = ReturnType<typeof openGraph>;

export const OLD = { tag: "old" };

const isPageTwo = ({ offset }: Record<string, unknown>) => offset === PAGE;

export async function openWithPageTwoPending(host: GraphHost) {
	host.seedResponse("get_commit_graph", graphOf(pageFrom(0, OLD)));
	const pageTwo = host.holdNextReply("get_commit_graph", isPageTwo);
	const retry = host.holdNextReply("get_commit_graph", isPageTwo);
	const graph = openGraph();
	await screen.findByText("old commit 0");
	void jumpTo(graph.component, oidAt(PAGE, "old"));
	await pageTwo.entered;

	return {
		graph,
		pageTwo,
		retry,
		shownOids: () => graph.pages.commits.map(({ oid }) => oid),
	};
}

export async function isLoaded(
	graph: OpenGraph,
	oid: string,
): Promise<boolean> {
	const scrolls = recordScrolls();
	await jumpTo(graph.component, oid);
	await repliesShown();

	return scrolls.length > 0;
}

/** More requests than any search should need, so reaching it means the search has
 *  no bound. Without it these tests hang instead of failing. */
export const RUNAWAY = 25;

export function answerLaterPages(
	host: GraphHost,
	answer: () => GraphResponse,
): void {
	host.answers("get_commit_graph", () => {
		const asked = host.count("get_commit_graph");
		if (asked === 1) return graphOf(pageFrom(0));

		if (asked > RUNAWAY + 1) return graphOf([]);

		return answer();
	});
}

export async function openLoaded(): Promise<OpenGraph> {
	const graph = openGraph();
	await screen.findByText("commit 0");

	return graph;
}

export async function jumpToRow(host: GraphHost, row: number) {
	const graph = openGraph();
	await screen.findByText("commit 0");
	await repliesShown();
	const before = host.count("get_commit_graph");
	const scrolls = recordScrolls();
	await jumpTo(graph.component, oidAt(row));
	await repliesShown();

	return { reads: host.count("get_commit_graph") - before, scrolls };
}
