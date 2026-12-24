import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { makeCommit, makeRef } from "../../__tests__/helpers/factories.js";
import { columnWidth } from "../../__tests__/helpers/graph-columns.js";
import { graphOf, PAGE } from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { jumpTo } from "../../__tests__/helpers/graph-jump.js";
import {
	commitAt,
	oidAt,
	pageFrom,
} from "../../__tests__/helpers/graph-pages.js";
import { showingCommit } from "../../__tests__/helpers/graph-props.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { GraphCommit } from "../../lib/command-replies.js";

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe("refreshes that arrive while one is running", () => {
	function graphSaying(summary: string) {
		return graphOf([makeCommit({ oid: "5".repeat(40), summary })]);
	}

	it("wait for it", async () => {
		host.holdNextReply("refresh_commit_graph");
		const graph = openGraph({ refreshSignal: 0 });
		await screen.findByText("first commit");
		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();

		await graph.rerender({ refreshSignal: 2 });
		await repliesShown();

		expect(host.count("refresh_commit_graph")).toBe(1);
	});

	it("are caught up with once, after a pause, and what that read says is shown", async () => {
		const scheduler = new FakeScheduler();
		const first = host.holdNextReply("refresh_commit_graph");
		const catchUp = host.holdNextReply("refresh_commit_graph");
		const graph = openGraph({ refreshSignal: 0 }, { scheduler });
		await screen.findByText("first commit");
		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();
		await graph.rerender({ refreshSignal: 2 });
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

// A rebuild replaces the whole commit list. It must ask the backend for as many rows
// as the graph already holds, or every page the user scrolled through is dropped and
// the author column fits page one alone again.
describe("a rebuild after the user read a second page", () => {
	/** The widest author is on the second page only. */
	const NARROW = { author_name: "Ann" };
	const WIDE = { author_name: "Wilhelmina Wollstonecraft" };
	const PAGES = [pageFrom(0, NARROW), pageFrom(PAGE, WIDE)];

	/** Answers a rebuild with as many rows as it says the graph holds, never fewer
	 *  than one page and never more than `available`. */
	function answerRebuildsWith(available: number): void {
		host.answers("refresh_commit_graph", ({ loaded }) => {
			const asked = Math.max(Number(loaded ?? 0), PAGE);

			return graphOf(PAGES.flat().slice(0, Math.min(asked, available)));
		});
	}

	async function openTwoPages() {
		host.answers("get_commit_graph", ({ offset }) =>
			graphOf(PAGES[Number(offset) / PAGE] ?? []),
		);
		const graph = openGraph({ refreshSignal: 0 });
		await screen.findByText("commit 0");
		await jumpTo(graph.component, oidAt(PAGE));
		await repliesShown();

		return graph;
	}

	it("asks for as many rows as the graph already holds", async () => {
		answerRebuildsWith(2 * PAGE);
		const graph = await openTwoPages();

		await graph.rerender({ refreshSignal: 1 });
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
		answerRebuildsWith(2 * PAGE);
		const graph = await openTwoPages();

		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();

		expect(graph.component.loadedRows()).toBe(2 * PAGE);
	});

	it("keeps the author width the second page earned", async () => {
		answerRebuildsWith(2 * PAGE);
		const graph = await openTwoPages();
		const widened = columnWidth(graph.container, "author");

		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();

		expect(columnWidth(graph.container, "author")).toBe(widened);
	});

	it("narrows the author column when the history really lost those commits", async () => {
		answerRebuildsWith(PAGE);
		const graph = await openTwoPages();
		const widened = columnWidth(graph.container, "author");

		await graph.rerender({ refreshSignal: 1 });
		await repliesShown();

		expect(columnWidth(graph.container, "author")).toBeLessThan(widened);
	});
});

// Another part of the app rebuilt the cached graph, with its refs changed and its
// rows the same, so the graph reads the cache again rather than the repository.
describe("a newer graph in the cache", () => {
	const SELECTED = oidAt(0);

	let scheduler: FakeScheduler;
	let shown: readonly GraphCommit[];
	let selections: string[];

	beforeEach(() => {
		scheduler = new FakeScheduler();
		shown = [];
		selections = [];
		const cached = [
			commitAt(0, {
				in_head_chain: true,
				refs: [makeRef({ short_name: "moved-here" })],
			}),
			...pageFrom(0).slice(1),
			...pageFrom(PAGE),
		];
		host.answers("get_commit_graph", ({ offset, loaded }) =>
			loaded === undefined
				? graphOf(pageFrom(Number(offset)))
				: graphOf(cached, { revision: 2 }),
		);
	});

	async function openTwoPages() {
		const graph = openGraph(
			{
				cachedGraphRevision: 1,
				...showingCommit(SELECTED),
				oncommitnavigate: (oid) => selections.push(oid),
				oncommitschange: (commits) => {
					shown = commits;
				},
			},
			{ scheduler },
		);
		await screen.findByText("commit 0");
		await jumpTo(graph.component, oidAt(PAGE));
		await repliesShown();

		return graph;
	}

	function cachedReads() {
		return host
			.sent("get_commit_graph")
			.filter(({ loaded }) => loaded !== undefined);
	}

	async function runTimers(): Promise<void> {
		await repliesShown();
		scheduler.flush();
		await repliesShown();
	}

	it("is read, as deep as the one on screen, while the tab is shown", async () => {
		const graph = await openTwoPages();

		await graph.rerender({ cachedGraphRevision: 2 });
		await runTimers();

		expect(cachedReads()).toEqual([
			{ path: "/test/repo", offset: 0, loaded: 2 * PAGE },
		]);
		expect(shown[0].refs).toEqual([makeRef({ short_name: "moved-here" })]);
	});

	it("is not read while the tab is hidden", async () => {
		const graph = await openTwoPages();

		await graph.rerender({ tabActive: false, cachedGraphRevision: 2 });
		await runTimers();

		expect(cachedReads()).toEqual([]);
	});

	it("is read once the hidden tab is shown", async () => {
		const graph = await openTwoPages();
		await graph.rerender({ tabActive: false, cachedGraphRevision: 2 });

		await graph.rerender({ tabActive: true });
		await runTimers();

		expect(cachedReads()).toHaveLength(1);
		expect(shown[0].refs).toEqual([makeRef({ short_name: "moved-here" })]);
	});

	it("keeps the rows read and the selected commit, and reads no repository", async () => {
		const graph = await openTwoPages();

		await graph.rerender({ cachedGraphRevision: 2 });
		await runTimers();

		const row = screen
			.getByText("commit 0")
			.closest("[data-testid=commit-row]");
		expect(graph.component.loadedRows()).toBe(2 * PAGE);
		expect(row).toHaveAttribute("aria-selected", "true");
		expect(selections).toEqual([]);
		expect(host.sent("refresh_commit_graph")).toEqual([]);
	});
});
