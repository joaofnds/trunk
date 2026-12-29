import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { makeRef } from "../../__tests__/helpers/factories.js";
import { FakeGraphSelection } from "../../__tests__/helpers/fake-graph-selection.svelte.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	commitAt,
	oidAt,
	pageFrom,
} from "../../__tests__/helpers/graph/graph-pages.js";
import {
	answerRebuildsWith,
	graphSaying,
	openAnsweredPages,
	openTwoPages,
	runTimers,
} from "../../__tests__/helpers/graph/rebuilt-graph.js";
import { columnWidth } from "../../__tests__/helpers/graph-columns.js";
import { graphOf, PAGE } from "../../__tests__/helpers/graph-commits.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import CommitGraph from "./CommitGraph.svelte";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
	describe("refreshes that arrive while one is running", () => {
		it("wait for it", async () => {
			host.holdNextReply("refresh_commit_graph");
			const graph = openGraph();
			await screen.findByText("first commit");
			await graph.changes.change("graph");
			await repliesShown();

			await graph.changes.change("graph");
			await repliesShown();

			expect(host.count("refresh_commit_graph")).toBe(1);
		});

		it("are caught up with once, after a pause, and what that read says is shown", async () => {
			const scheduler = new FakeScheduler();
			const first = host.holdNextReply("refresh_commit_graph");
			const catchUp = host.holdNextReply("refresh_commit_graph");
			const graph = openGraph({}, { scheduler });
			await screen.findByText("first commit");
			await graph.changes.change("graph");
			await repliesShown();
			await graph.changes.change("graph");
			await repliesShown();
			first.release(graphSaying("first refresh"));
			await repliesShown();
			expect(host.count("refresh_commit_graph")).toBe(1);

			scheduler.advanceBy(200);
			await catchUp.entered;
			catchUp.release(graphSaying("caught-up refresh"));
			await repliesShown();

			expect(host.count("refresh_commit_graph")).toBe(2);
			expect(screen.getByText("caught-up refresh")).toBeInTheDocument();
			expect(screen.queryByText("first refresh")).not.toBeInTheDocument();
		});
	});

	describe("a rebuild after the user read a second page", () => {
		it("asks for as many rows as the graph already holds", async () => {
			answerRebuildsWith(host, 2 * PAGE);
			const graph = await openAnsweredPages(host);

			await graph.changes.change("graph");
			await repliesShown();

			expect(host.sent("refresh_commit_graph")).toEqual([
				{
					path: "/test/repo",
					loaded: 2 * PAGE,
					shownRevision: expect.any(Number),
				},
			]);
		});

		it("keeps every commit the graph had read", async () => {
			answerRebuildsWith(host, 2 * PAGE);
			const graph = await openAnsweredPages(host);

			await graph.changes.change("graph");
			await repliesShown();

			expect(graph.pages.commits.length).toBe(2 * PAGE);
		});

		it("keeps the author width the second page earned", async () => {
			answerRebuildsWith(host, 2 * PAGE);
			const graph = await openAnsweredPages(host);
			const widened = columnWidth(graph.container, "author");

			await graph.changes.change("graph");
			await repliesShown();

			expect(columnWidth(graph.container, "author")).toBe(widened);
		});

		it("narrows the author column when the history really lost those commits", async () => {
			answerRebuildsWith(host, PAGE);
			const graph = await openAnsweredPages(host);
			const widened = columnWidth(graph.container, "author");

			await graph.changes.change("graph");
			await repliesShown();

			expect(columnWidth(graph.container, "author")).toBeLessThan(widened);
		});
	});

	describe("a newer graph in the cache", () => {
		const SELECTED = oidAt(0);

		let scheduler: FakeScheduler;
		let selection: FakeGraphSelection;

		beforeEach(() => {
			scheduler = new FakeScheduler();
			selection = FakeGraphSelection.of(SELECTED);

			const cached = [
				commitAt(0, {
					in_head_chain: true,
					refs: [makeRef({ short_name: "moved-here" })],
				}),
				...pageFrom(0).slice(1),
				...pageFrom(PAGE),
			];

			host.answers("get_commit_graph", ({ offset }) =>
				graphOf(pageFrom(offset)),
			);
			host.seedResponse("get_graph_prefix", graphOf(cached, { revision: 2 }));
		});

		it("is read, as deep as the one on screen, while the tab is shown", async () => {
			const graph = await openTwoPages(scheduler, selection);

			await graph.changes.publish(2);
			await runTimers(scheduler);

			expect(host.sent("get_graph_prefix")).toEqual([
				{ path: "/test/repo", loaded: 2 * PAGE },
			]);
			expect(graph.pages.commits[0].refs).toEqual([
				makeRef({ short_name: "moved-here" }),
			]);
		});

		it("is not read while the tab is hidden", async () => {
			const graph = await openTwoPages(scheduler, selection);

			await graph.rerender({ tabActive: false });
			await graph.changes.publish(2);
			await runTimers(scheduler);

			expect(host.count("get_graph_prefix")).toBe(0);
		});

		it("is read once the hidden tab is shown", async () => {
			const graph = await openTwoPages(scheduler, selection);
			await graph.rerender({ tabActive: false });
			await graph.changes.publish(2);

			await graph.rerender({ tabActive: true });
			await runTimers(scheduler);

			expect(host.count("get_graph_prefix")).toBe(1);
			expect(graph.pages.commits[0].refs).toEqual([
				makeRef({ short_name: "moved-here" }),
			]);
		});

		it("keeps the rows read and the selected commit, and reads no repository", async () => {
			const graph = await openTwoPages(scheduler, selection);

			await graph.changes.publish(2);
			await runTimers(scheduler);

			const row = screen
				.getByText("commit 0")
				.closest("[data-testid=commit-row]");
			expect(graph.pages.commits.length).toBe(2 * PAGE);
			expect(row).toHaveAttribute("aria-selected", "true");
			expect(selection.asked).toEqual([]);
			expect(host.sent("refresh_commit_graph")).toEqual([]);
		});
	});
});
