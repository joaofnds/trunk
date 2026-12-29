import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import { jumpTo } from "../../__tests__/helpers/graph/graph-jump.js";
import {
	commitAt,
	oidAt,
	pageFrom,
} from "../../__tests__/helpers/graph/graph-pages.js";
import {
	answerLaterPages,
	isLoaded,
	jumpToRow,
	OLD,
	openLoaded,
	openWithPageTwoPending,
	RUNAWAY,
} from "../../__tests__/helpers/graph/later-pages.js";
import { graphOf, PAGE } from "../../__tests__/helpers/graph-commits.js";
import {
	type OpenGraph,
	openGraph,
} from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { CommandError, GraphCommit } from "../../lib/command-replies.js";
import CommitGraph from "./CommitGraph.svelte";

const UNAVAILABLE: CommandError = {
	code: "graph_metadata",
	message: "page unavailable",
};

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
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

		it("puts git's reason under what failed", async () => {
			host.refusesNext("get_commit_graph", {
				code: "git_error",
				message: "object not found",
			});

			openGraph();

			expect(
				await screen.findByText("Could not load the commits"),
			).toBeVisible();
			expect(screen.getByText("object not found")).toBeVisible();
		});
	});

	// A loaded row is not necessarily in the DOM, so what the list holds is observed
	// through scrollToOid, which scrolls only for a commit it can find.
	describe("a page still loading while the graph is rebuilt", () => {
		const NEW = { tag: "new" };

		it("is dropped when it describes the graph the rebuild replaced", async () => {
			const { graph, pageTwo, shownOids } = await openWithPageTwoPending(host);

			graph.pages.show(graphOf(pageFrom(0, NEW)));
			await repliesShown();
			pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
			await repliesShown();

			expect(shownOids()).toEqual(pageFrom(0, NEW).map(({ oid }) => oid));
		});

		it("is dropped when the rebuild came from a refresh", async () => {
			host.seedResponse("refresh_commit_graph", graphOf(pageFrom(0, NEW)));
			const { graph, pageTwo, shownOids } = await openWithPageTwoPending(host);

			await graph.changes.change("graph");
			await repliesShown();
			pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
			await repliesShown();

			expect(shownOids()).toEqual(pageFrom(0, NEW).map(({ oid }) => oid));
		});

		it("is asked for again, and reaches the rebuilt graph's own rows", async () => {
			const { graph, pageTwo, retry } = await openWithPageTwoPending(host);
			graph.pages.show(graphOf(pageFrom(0, NEW)));
			await repliesShown();
			pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
			await repliesShown();

			retry.release(graphOf(pageFrom(PAGE, NEW)));
			await repliesShown();

			expect(await isLoaded(graph, oidAt(PAGE, "new"))).toBe(true);
		});

		it("is appended when no rebuild interrupted it", async () => {
			const { graph, pageTwo } = await openWithPageTwoPending(host);

			pageTwo.release(graphOf(pageFrom(PAGE, OLD)));
			await repliesShown();

			expect(await isLoaded(graph, oidAt(PAGE, "old"))).toBe(true);
		});
	});

	describe("looking for a commit that never arrives", () => {
		const MISSING = "missing".padStart(40, "0");

		it("stops when every page request fails", async () => {
			answerLaterPages(host, () => {
				throw UNAVAILABLE;
			});
			const graph = await openLoaded();

			await jumpTo(graph.component, MISSING);
			await repliesShown();

			expect(host.count("get_commit_graph") - 1).toBeLessThan(RUNAWAY);
		});

		it("stops when every page is dropped as stale", async () => {
			let graph: OpenGraph;
			answerLaterPages(host, () => {
				graph.pages.show(graphOf(pageFrom(0, { tag: "new" })));
				return graphOf(pageFrom(PAGE));
			});
			graph = await openLoaded();

			await jumpTo(graph.component, MISSING);
			await repliesShown();

			expect(host.count("get_commit_graph") - 1).toBeLessThan(RUNAWAY);
		});

		it("shows the failure and a way to retry once it gives up", async () => {
			answerLaterPages(host, () => {
				throw UNAVAILABLE;
			});
			const graph = await openLoaded();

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

		it("loads the rows down to the commit in one request", async () => {
			const { reads, scrolls } = await jumpToRow(host, 2500);

			expect(reads).toBe(1);
			expect(scrolls).not.toEqual([]);
		});

		it("asks once for a commit the graph does not hold", async () => {
			const { reads, scrolls } = await jumpToRow(host, TOTAL + 1);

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
});
