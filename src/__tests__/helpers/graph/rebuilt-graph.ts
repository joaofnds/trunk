import { screen } from "@testing-library/svelte";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { makeCommit } from "../factories.js";
import type { FakeGraphSelection } from "../fake-graph-selection.svelte.js";
import { graphOf, PAGE } from "../graph-commits.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import type { GraphHost } from "./graph-host.js";
import { jumpTo } from "./graph-jump.js";
import { oidAt, pageFrom } from "./graph-pages.js";

export function graphSaying(summary: string) {
	return graphOf([makeCommit({ oid: "5".repeat(40), summary })]);
}

/** The widest author is on the second page only. */
const NARROW = { author_name: "Ann" };

const WIDE = { author_name: "Wilhelmina Wollstonecraft" };

const PAGES = [pageFrom(0, NARROW), pageFrom(PAGE, WIDE)];

export function answerRebuildsWith(host: GraphHost, available: number): void {
	host.answers("refresh_commit_graph", ({ loaded }) => {
		const asked = Math.max(loaded, PAGE);
		const commits = PAGES.flat().slice(0, Math.min(asked, available));

		return graphOf(commits, { has_more: asked < available });
	});
}

export async function openAnsweredPages(host: GraphHost) {
	host.answers("get_commit_graph", ({ offset }) =>
		graphOf(PAGES[offset / PAGE] ?? []),
	);
	const graph = openGraph();
	await screen.findByText("commit 0");
	await jumpTo(graph.component, oidAt(PAGE));
	await repliesShown();

	return graph;
}

export async function openTwoPages(
	scheduler: FakeScheduler,
	selection: FakeGraphSelection,
) {
	const graph = openGraph({ selection }, { scheduler });
	await screen.findByText("commit 0");
	await jumpTo(graph.component, oidAt(PAGE));
	await repliesShown();

	return graph;
}

export async function runTimers(scheduler: FakeScheduler): Promise<void> {
	await repliesShown();
	scheduler.flush();
	await repliesShown();
}
