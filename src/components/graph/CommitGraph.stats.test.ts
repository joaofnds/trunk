import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { hideColumns } from "../../__tests__/helpers/graph-columns.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { historyOf } from "../../__tests__/helpers/graph-pages.js";
import { listViewport } from "../../__tests__/helpers/graph-panning.js";
import GraphRefreshHarness from "../../__tests__/helpers/graph-refresh-harness.svelte";
import {
	drawFramesByHand,
	layOutWindow,
} from "../../__tests__/helpers/graph-window.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import type { GraphCommit } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";

/** The most rows one request for the numbers of the Diff column asks about. */
const BATCH = 32;
const UNAVAILABLE: TrunkError = {
	code: "io_error",
	message: "stats unavailable",
};

function statsOf(commits: readonly GraphCommit[]) {
	return Object.fromEntries(
		commits.map(({ oid }) => [
			oid,
			{ files_changed: 1, insertions: 11, deletions: 0 },
		]),
	);
}

describe("the numbers in the Diff column", () => {
	let host: GraphHost;
	let clock: FakeScheduler;

	beforeEach(() => {
		layOutWindow();
		clock = new FakeScheduler();
		host = GraphHost.untilTestEnds();
		const rows = historyOf(1);
		host.seedCommits(rows);
		host.seedResponse("get_commit_stats", statsOf(rows));
	});

	it("are read once a hidden column is shown, and not before", async () => {
		hideColumns(host, "diff");
		openGraph();
		await screen.findByText("commit 0");
		await repliesShown();
		const readWhileHidden = host.count("get_commit_stats");
		await host.openMenuOn(screen.getByTestId("column-header"));

		host.contextMenu.choose("Diff");

		expect(await screen.findByTestId("diff-stat-bar")).toBeInTheDocument();
		expect(readWhileHidden).toBe(0);
		expect(host.count("get_commit_stats")).toBe(1);
	});

	it("are not read in a hidden tab", async () => {
		openGraph({ tabActive: false });
		await screen.findByText("commit 0");
		await repliesShown();

		expect(host.count("get_commit_stats")).toBe(0);
		expect(host.count("get_wip_diff_stats")).toBe(0);
	});

	it("are read once the hidden tab is shown", async () => {
		const graph = openGraph({ tabActive: false });
		await screen.findByText("commit 0");

		await graph.rerender({ tabActive: true });

		expect(await screen.findByTestId("diff-stat-bar")).toBeInTheDocument();
		expect(host.count("get_commit_stats")).toBe(1);
	});

	describe("when they cannot be read", () => {
		const logged: unknown[][] = [];

		beforeEach(() => {
			const native = console.error;
			onTestFinished(() => {
				console.error = native;
			});
			logged.length = 0;
			console.error = (...args) => logged.push(args);
			host.refusesNext("get_commit_stats", UNAVAILABLE);
		});

		it("are not asked for again on their own, and the failure is logged once", async () => {
			openGraph({}, { scheduler: clock });
			await repliesShown();

			clock.flush();
			await repliesShown();

			expect(host.count("get_commit_stats")).toBe(1);
			expect(logged).toEqual([["Coalesced task failed", UNAVAILABLE]]);
		});

		it("are asked for again by a refresh that finds the graph unchanged", async () => {
			host.seedResponse("refresh_commit_graph", null);
			const graph = openGraph({ refreshSignal: 0 });
			await repliesShown();

			await graph.rerender({ refreshSignal: 1 });

			expect(await screen.findByTestId("diff-stat-bar")).toBeInTheDocument();
		});
	});
});

describe("the numbers of a history longer than the window", () => {
	const HISTORY = historyOf(150);

	let host: RepositoryReadHost;
	let clock: FakeScheduler;

	beforeEach(() => {
		clock = new FakeScheduler();
		host = RepositoryReadHost.untilTestEnds();
		host.seedGraph(graphOf(HISTORY), statsOf(HISTORY));
	});

	function additionsOn(row: number): Element | null | undefined {
		return screen
			.getByText(`commit ${row}`)
			.closest("[data-testid=commit-row]")
			?.querySelector('[data-diff-seg="add"]');
	}

	async function numbersShownOn(row: number): Promise<void> {
		await waitFor(() => expect(additionsOn(row)).toBeTruthy());
	}

	/** The row after the last one the list has mounted. */
	function mountedEnd(container: HTMLElement): number {
		const rows = container.querySelectorAll<HTMLElement>(
			"[data-original-index]",
		);

		return (
			Math.max(...[...rows].map((row) => Number(row.dataset.originalIndex))) + 1
		);
	}

	/** Every row the graph asked about, a request at a time. */
	function rowsAsked(): number[][] {
		return host
			.sent("get_commit_stats")
			.map(({ offset, count }) =>
				Array.from({ length: Number(count) }, (_, i) => Number(offset) + i),
			);
	}

	async function scrollToRow(
		container: HTMLElement,
		row: number,
		nextFrame: () => Promise<void>,
	): Promise<void> {
		await fireEvent.scroll(listViewport(container), {
			target: { scrollTop: row * ROW_HEIGHT },
		});
		await nextFrame();
	}

	it("are read for the mounted rows alone, a batch at a time, past a batch that has none", async () => {
		layOutWindow({ viewportHeight: 1400 });
		host.seedGraph(graphOf(HISTORY), statsOf(HISTORY.slice(BATCH)));
		const { container } = openGraph({}, { scheduler: clock });
		await numbersShownOn(2 * BATCH);
		clock.advanceBy(200);
		await repliesShown();

		const mounted = Array.from({ length: mountedEnd(container) }, (_, i) => i);

		expect(rowsAsked().flat()).toEqual(mounted);
		expect(rowsAsked().filter((batch) => batch.length > BATCH)).toEqual([]);
		expect(additionsOn(0)).toBeNull();
	});

	it("are read next for where a scroll ends while a batch is still read", async () => {
		layOutWindow();
		const nextFrame = drawFramesByHand();
		const first = host.holdNextReply("get_commit_stats");
		const { container } = openGraph({}, { scheduler: clock });
		await first.entered;
		await screen.findByText("commit 0");
		await nextFrame();
		await scrollToRow(container, 70, nextFrame);
		const askedWhileBusy = rowsAsked().length;

		first.release(statsOf(HISTORY.slice(0, BATCH)));
		await numbersShownOn(70);

		expect(askedWhileBusy).toBe(1);
		expect(rowsAsked()[1][0]).toBeGreaterThan(BATCH);
	});

	it("are asked for once a row, a row without any included, as the list scrolls to and fro", async () => {
		layOutWindow();
		const nextFrame = drawFramesByHand();
		const bare = 55;
		host.seedGraph(graphOf(HISTORY), statsOf(HISTORY.toSpliced(bare, 1)));
		const { container } = openGraph({}, { scheduler: clock });
		await screen.findAllByTestId("diff-stat-bar");
		await nextFrame();

		await scrollToRow(container, 70, nextFrame);
		await numbersShownOn(90);
		await scrollToRow(container, 50, nextFrame);
		await numbersShownOn(30);

		const asked = rowsAsked().flat();
		expect(asked).toContain(bare);
		expect(asked).toHaveLength(new Set(asked).size);
	});

	it("are read for the row that comes into view when the uncommitted changes go", async () => {
		layOutWindow();
		const nextFrame = drawFramesByHand();
		const { container } = render(GraphRefreshHarness, {
			props: { withWip: true },
			context: clockContext(clock),
		});
		await screen.findByText("commit 0");
		await nextFrame();
		await scrollToRow(container, 70, nextFrame);
		await numbersShownOn(90);
		const end = mountedEnd(container) - 1;
		await numbersShownOn(end - 1);
		await repliesShown();
		clock.flush();
		await repliesShown();

		await fireEvent.click(screen.getByRole("button", { name: "Clear WIP" }));

		await numbersShownOn(end);
	});
});
