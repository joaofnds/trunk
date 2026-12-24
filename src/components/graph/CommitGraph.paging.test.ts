import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { graphOf, PAGE } from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { jumpTo } from "../../__tests__/helpers/graph-jump.js";
import {
	commitAt,
	oidAt,
	pageFrom,
} from "../../__tests__/helpers/graph-pages.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import type { GraphCommit, GraphResponse } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";

type OpenGraph = ReturnType<typeof openGraph>;

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe("where the graph opens", () => {
	it("reads no further once HEAD's history is on screen, HEAD detached", async () => {
		const page = Array.from({ length: PAGE }, (_, row) =>
			commitAt(row, { in_head_chain: row >= 3 }),
		);
		host.seedCommits(page);

		openGraph();
		await screen.findByText("commit 3");
		await repliesShown();

		expect(host.count("get_commit_graph")).toBe(1);
	});
});

// A page the user scrolled for reads the graph as it was before a rebuild. If it
// lands after the rebuild, its commits describe a layout that no longer exists, and
// appending them mixes two graphs in one list.
//
// The list renders only a window, so a loaded row is not necessarily in the DOM.
// What it holds is observed through scrollToOid, which scrolls only for a commit it
// can find and reads more history when it cannot.
describe("a page still loading while the graph is rebuilt", () => {
	const OLD = { tag: "old" };
	const NEW = { tag: "new" };
	const isPageTwo = ({ offset }: Record<string, unknown>) => offset === PAGE;

	/** Opens the graph's first page and asks for the second, which the test holds,
	 *  along with the request that would follow it. */
	async function openWithPageTwoPending() {
		let shown: readonly GraphCommit[] = [];
		host.seedResponse("get_commit_graph", graphOf(pageFrom(0, OLD)));
		const pageTwo = host.holdNextReply("get_commit_graph", isPageTwo);
		const retry = host.holdNextReply("get_commit_graph", isPageTwo);
		const graph = openGraph({
			refreshSignal: 0,
			oncommitschange: (commits) => {
				shown = commits;
			},
		});
		await screen.findByText("old commit 0");
		void jumpTo(graph.component, oidAt(PAGE, "old"));
		await pageTwo.entered;

		return {
			graph,
			pageTwo,
			retry,
			shownOids: () => shown.map(({ oid }) => oid),
		};
	}

	/** Whether the loaded list holds this commit. */
	async function isLoaded(graph: OpenGraph, oid: string): Promise<boolean> {
		const scrolls = recordScrolls();
		await jumpTo(graph.component, oid);
		await repliesShown();

		return scrolls.length > 0;
	}

	it("is dropped when it describes the graph the rebuild replaced", async () => {
		const { graph, pageTwo, shownOids } = await openWithPageTwoPending();

		graph.component.showGraph(graphOf(pageFrom(0, NEW)));
		await repliesShown();
		pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
		await repliesShown();

		expect(shownOids()).toEqual(pageFrom(0, NEW).map(({ oid }) => oid));
	});

	// The watcher, a commit and a checkout all rebuild through refreshSignal, not
	// through a direct showGraph call.
	it("is dropped when the rebuild came from a refresh", async () => {
		host.seedResponse("refresh_commit_graph", graphOf(pageFrom(0, NEW)));
		const { graph, pageTwo, shownOids } = await openWithPageTwoPending();

		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();
		pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
		await repliesShown();

		expect(shownOids()).toEqual(pageFrom(0, NEW).map(({ oid }) => oid));
	});

	// scrollToOid is still looking for the row it was asked for, so it asks again,
	// and the offset it asks with has to index the new layout.
	it("is asked for again, and reaches the rebuilt graph's own rows", async () => {
		const { graph, pageTwo, retry } = await openWithPageTwoPending();
		graph.component.showGraph(graphOf(pageFrom(0, NEW)));
		await repliesShown();
		pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
		await repliesShown();

		retry.release(graphOf(pageFrom(PAGE, NEW)));
		await repliesShown();

		expect(await isLoaded(graph, oidAt(PAGE, "new"))).toBe(true);
	});

	it("is appended when no rebuild interrupted it", async () => {
		const { graph, pageTwo } = await openWithPageTwoPending();

		pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
		await repliesShown();

		expect(await isLoaded(graph, oidAt(PAGE, "old"))).toBe(true);
	});
});

// scrollToOid reads pages until it finds the row it was asked for. A page yields
// nothing when the request rejects, or when it lands after a rebuild and is
// dropped. Neither grows the list, so a loop that retries until the list grows
// never stops, and a dropped page sets no error at all.
describe("looking for a commit that never arrives", () => {
	const MISSING = "missing".padStart(40, "0");
	/** More requests than any search should need, so reaching it means the search has
	 *  no bound. Without it these tests hang instead of failing. */
	const RUNAWAY = 25;
	const UNAVAILABLE: TrunkError = {
		code: "graph_metadata",
		message: "page unavailable",
	};

	/** Has the first page arrive and `answer` decide every one after it. Past the
	 *  runaway bound the history reads as exhausted, so the count is what fails. */
	function answerLaterPages(answer: () => GraphResponse): void {
		host.answers("get_commit_graph", () => {
			const asked = host.count("get_commit_graph");
			if (asked === 1) return graphOf(pageFrom(0));
			if (asked > RUNAWAY + 1) return graphOf([]);

			return answer();
		});
	}

	async function opened(): Promise<OpenGraph> {
		const graph = openGraph();
		await screen.findByText("commit 0");

		return graph;
	}

	it("stops when every page request fails", async () => {
		answerLaterPages(() => {
			throw UNAVAILABLE;
		});
		const graph = await opened();

		await jumpTo(graph.component, MISSING);
		await repliesShown();

		expect(host.count("get_commit_graph") - 1).toBeLessThan(RUNAWAY);
	});

	it("stops when every page is dropped as stale", async () => {
		let graph: OpenGraph;
		answerLaterPages(() => {
			graph.component.showGraph(graphOf(pageFrom(0, { tag: "new" })));
			return graphOf(pageFrom(PAGE));
		});
		graph = await opened();

		await jumpTo(graph.component, MISSING);
		await repliesShown();

		expect(host.count("get_commit_graph") - 1).toBeLessThan(RUNAWAY);
	});

	it("shows the failure and a way to retry once it gives up", async () => {
		answerLaterPages(() => {
			throw UNAVAILABLE;
		});
		const graph = await opened();

		await jumpTo(graph.component, MISSING);
		await repliesShown();

		expect(screen.getByText("page unavailable")).toBeInTheDocument();
		expect(screen.getByRole("button", { name: "Retry" })).toHaveClass(
			"border-border",
		);
	});
});

// A commit thousands of rows down is reached in one request, which the backend
// answers with every row down to it, rather than one page at a time.
describe("reaching a commit deep in history", () => {
	const TOTAL = 3000;

	/** Answers a page at a time, or every row down to the commit the request names,
	 *  and null for a commit the graph does not hold. */
	beforeEach(() => {
		host.answers("get_commit_graph", ({ offset, through }) => {
			const from = Number(offset ?? 0);
			const wanted = typeof through === "string" ? Number(through) : from;
			if (wanted >= TOTAL) return null;

			const end = Math.min(TOTAL, wanted + PAGE);
			return graphOf(
				Array.from({ length: end - from }, (_, i) =>
					commitAt(from + i, { in_head_chain: from + i === 0 }),
				),
			);
		});
	});

	async function scrollTo(row: number) {
		const graph = openGraph();
		await screen.findByText("commit 0");
		await repliesShown();
		const before = host.count("get_commit_graph");
		const scrolls = recordScrolls();
		await jumpTo(graph.component, oidAt(row));
		await repliesShown();

		return { reads: host.count("get_commit_graph") - before, scrolls };
	}

	it("loads the rows down to the commit in one request", async () => {
		const { reads, scrolls } = await scrollTo(2500);

		expect(reads).toBe(1);
		expect(scrolls).not.toEqual([]);
	});

	it("asks once for a commit the graph does not hold", async () => {
		const { reads, scrolls } = await scrollTo(TOTAL + 1);

		expect(reads).toBe(1);
		expect(scrolls).toEqual([]);
	});
});

// The lane, path and pill passes read every loaded row again on each page, so a row
// wrapped in reactive state makes every append cost more than the last. Handing the
// rows on as the backend sent them shows none is wrapped.
describe("rows loaded page by page", () => {
	it("are the rows the backend sent, not copies of them", async () => {
		const served: GraphCommit[] = [];
		let shown: readonly GraphCommit[] = [];
		host.answers("get_commit_graph", ({ offset }) => {
			const page = pageFrom(Number(offset ?? 0));
			served.push(...page);
			return graphOf(page);
		});
		const graph = openGraph({
			oncommitschange: (commits) => {
				shown = commits;
			},
		});
		await screen.findByText("commit 0");

		await jumpTo(graph.component, oidAt(PAGE));
		await repliesShown();

		expect(shown).toHaveLength(2 * PAGE);
		expect(shown.filter((row, i) => row !== served[i])).toEqual([]);
	});
});
