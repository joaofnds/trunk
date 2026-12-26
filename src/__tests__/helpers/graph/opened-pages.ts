import { screen } from "@testing-library/svelte";
import type { GraphCommit } from "../../../lib/command-replies.js";
import type { GraphRow } from "../../../lib/graph/wip-row.js";
import { graphOf, PAGE } from "../graph-commits.js";
import { openGraph } from "../open-graph.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { listViewport } from "./graph-panning.js";

export async function openPages() {
	const handedOn: { rows: readonly GraphRow[]; atEnd: boolean }[] = [];
	const graph = openGraph({
		onrows: ({ rows, hasMore }) => handedOn.push({ rows, atEnd: !hasMore }),
	});
	await screen.findByText("commit 0");

	return { graph, handedOn, viewport: listViewport(graph.container) };
}

export function lastPageAsked(host: RepositoryReadHost) {
	return host.sent("get_commit_graph").at(-1);
}

export function firstPage(rows: readonly GraphCommit[], revision: number) {
	return graphOf(rows.slice(0, PAGE), { revision });
}
