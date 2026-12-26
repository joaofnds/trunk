import { fireEvent, screen } from "@testing-library/svelte";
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

const UNAVAILABLE: TrunkError = {
	code: "graph_metadata",
	message: "page unavailable",
};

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

describe("a history that cannot be read", () => {
	it("says why and reads it on Retry", async () => {
		host.answers("get_commit_graph", () => {
			throw UNAVAILABLE;
		});
		openGraph();
		expect(await screen.findByRole("alert")).toHaveTextContent(
			"page unavailable",
		);
		host.seedCommits([commitAt(0)]);

		await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

		expect(await screen.findByText("commit 0")).toBeInTheDocument();
		expect(screen.queryByText("page unavailable")).toBeNull();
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

	async function openWithPageTwoPending() {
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

	async function isLoaded(graph: OpenGraph, oid: string): Promise<boolean> {
		const scrolls = recordScrolls();
		await jumpTo(graph.component, oid);
		await repliesShown();

		return scrolls.length > 0;
	}

	it("is dropped when it describes the graph the rebuild replaced", async () => {
		const { graph, pageTwo, shownOids } = await openWithPageTwoPending();

		graph.pages.show(graphOf(pageFrom(0, NEW)));
		await repliesShown();
		pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
		await repliesShown();

		expect(shownOids()).toEqual(pageFrom(0, NEW).map(({ oid }) => oid));
	});

	it("is dropped when the rebuild came from a refresh", async () => {
		host.seedResponse("refresh_commit_graph", graphOf(pageFrom(0, NEW)));
		const { graph, pageTwo, shownOids } = await openWithPageTwoPending();

		await graph.changes.change("graph");
		await repliesShown();
		pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
		await repliesShown();

		expect(shownOids()).toEqual(pageFrom(0, NEW).map(({ oid }) => oid));
	});

	it("is asked for again, and reaches the rebuilt graph's own rows", async () => {
		const { graph, pageTwo, retry } = await openWithPageTwoPending();
		graph.pages.show(graphOf(pageFrom(0, NEW)));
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

describe("looking for a commit that never arrives", () => {
	const MISSING = "missing".padStart(40, "0");
	/** More requests than any search should need, so reaching it means the search has
	 *  no bound. Without it these tests hang instead of failing. */
	const RUNAWAY = 25;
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
			graph.pages.show(graphOf(pageFrom(0, { tag: "new" })));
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

		expect(screen.getByRole("status")).toHaveTextContent("page unavailable");
		expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
	});
});

describe("reaching a commit deep in history", () => {
	const TOTAL = 3000;

	beforeEach(() => {
		host.answers("get_commit_graph", ({ offset, through }) => {
			const wanted = through ? Number(through) : offset;
			if (wanted >= TOTAL) return null;

			const end = Math.min(TOTAL, wanted + PAGE);
			return graphOf(
				Array.from({ length: end - offset }, (_, i) =>
					commitAt(offset + i, { in_head_chain: offset + i === 0 }),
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
		host.answers("get_commit_graph", ({ offset }) => {
			const page = pageFrom(offset);
			served.push(...page);
			return graphOf(page);
		});
		const graph = openGraph();
		await screen.findByText("commit 0");

		await jumpTo(graph.component, oidAt(PAGE));
		await repliesShown();

		const shown = graph.pages.commits;
		expect(shown).toHaveLength(2 * PAGE);
		expect(shown.filter((row, i) => row !== served[i])).toEqual([]);
	});
});
