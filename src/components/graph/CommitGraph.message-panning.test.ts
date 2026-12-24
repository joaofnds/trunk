import { screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	hideColumns,
	observeListAt,
} from "../../__tests__/helpers/graph-columns.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import {
	dragThumbPastItsEnd,
	listViewport,
	scrollTableSideways,
	sidewaysThumb,
	sidewaysThumbEnd,
	wheelAt,
} from "../../__tests__/helpers/graph-panning.js";
import {
	commitsSaying,
	layOutSummaries,
	SUMMARY_ROW,
	summariesIn,
	summaryShifts,
	watchWrites,
} from "../../__tests__/helpers/message-panning.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { StoredColumnWidths } from "../../__tests__/helpers/stored-column-widths.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import { trackScrollActivity } from "../../lib/scroll/scrollbar-activity.js";

// 50 narrow glyphs measure 300px in the stubbed font and 20 measure 120.
const LONG = "a".repeat(50);
const SHORT = "b".repeat(20);
const ONE_LANE = LANE_WIDTH + 2 * COLUMN_PADDING_X;

let host: GraphHost;

// Without Branch/Tag and Graph, Message starts at the list's left edge.
beforeEach(() => {
	host = GraphHost.untilTestEnds();
	hideColumns(host, "ref", "graph");
});

function showOneLaneBeforeMessage(): void {
	new StoredColumnWidths(host).set({ graph: ONE_LANE });
	hideColumns(host, "ref");
}

/** Opens a graph whose rows say `summaries`, laid out with 100px of each showing. */
async function openMessages(
	...summaries: readonly string[]
): Promise<HTMLElement> {
	host.seedCommits(commitsSaying(summaries));
	const { container } = openGraph();
	await repliesShown();
	layOutSummaries(container);

	return container;
}

describe("a sideways wheel over Message", () => {
	it("moves every summary by the swipe, a stash's too", async () => {
		host.seedCommits(commitsSaying([LONG, SHORT], { stashes: [SHORT] }));
		const { container } = openGraph();
		await repliesShown();
		layOutSummaries(container);

		wheelAt(container, 50, { deltaX: 30 });
		await tick();

		expect(summaryShifts(container)).toEqual([30, 30, 30]);
	});

	// 300px of text shown in 100px runs 200px past its row.
	it("stops where the longest cut summary on screen ends", async () => {
		const graph = await openMessages(SHORT, LONG);

		wheelAt(graph, 50, { deltaX: 1000 });
		await tick();

		expect(summaryShifts(graph)[0]).toBe(200);
	});

	// The list mounts rows past its edges, and only the first row is on screen.
	it("stops where the summaries on screen end, whatever the rows off it hold", async () => {
		const graph = await openMessages(SHORT, LONG);
		layOutSummaries(graph, { bottom: SUMMARY_ROW });

		wheelAt(graph, 50, { deltaX: 1000 });
		await tick();

		expect(summaryShifts(graph)[0]).toBe(20);
	});

	it("pans from anywhere across a Message column wider than its floor", async () => {
		const graph = await openMessages(LONG);
		layOutSummaries(graph, { width: 400 });

		wheelAt(graph, 350, { deltaX: 30 });
		await tick();

		expect(summaryShifts(graph)).toEqual([30]);
	});

	// Graph is hidden, so it lies at the same point, 0px wide.
	it("pans from the first point of Message, which a hidden Graph does not claim", async () => {
		const graph = await openMessages(LONG);

		wheelAt(graph, 0, { deltaX: 30 });
		await tick();

		expect(summaryShifts(graph)).toEqual([30]);
	});

	it("pans with the Graph column shown before it", async () => {
		showOneLaneBeforeMessage();
		const graph = await openMessages(LONG);

		wheelAt(graph, ONE_LANE + 10, { deltaX: 30 });
		await tick();

		expect(summaryShifts(graph)).toEqual([30]);
	});

	it("leaves the summaries still under a swipe over the next column", async () => {
		const graph = await openMessages(LONG);

		wheelAt(graph, MESSAGE_FLOOR + 5, { deltaX: 30 });
		await tick();

		expect(summaryShifts(graph)).toEqual([0]);
	});

	it("leaves the summaries still under a swipe more vertical than sideways", async () => {
		const graph = await openMessages(LONG);

		wheelAt(graph, 50, { deltaX: 2, deltaY: 30 });
		await tick();

		expect(summaryShifts(graph)).toEqual([0]);
	});

	// A property changed on an element every row sits under cost 11ms a step in
	// WebKit, whether or not a rule read it (docs/performance-patterns.md), so a pan
	// writes to each summary's own text and nowhere else.
	it("writes to nothing but the summaries' text as it pans", async () => {
		const graph = await openMessages(LONG, SHORT);
		const written = watchWrites(screen.getByRole("listbox"));

		wheelAt(graph, 50, { deltaX: 30 });
		await tick();

		const texts = summariesIn(graph).map((summary) => summary.firstChild);
		expect(new Set(written())).toEqual(new Set(texts));
	});

	it("leaves the row of uncommitted changes where it is", async () => {
		host.seedCommits(commitsSaying([LONG]));
		const { container } = openGraph({ wipCount: 1, wipMessage: LONG });
		await repliesShown();
		layOutSummaries(container);
		const [wipSummary] = summariesIn(container);
		const written = watchWrites(wipSummary);

		wheelAt(container, 50, { deltaX: 30 });
		await tick();

		expect(written()).toEqual([]);
		expect(summaryShifts(container)[1]).toBe(30);
	});
});

describe("once the pan has gone further than the summaries now run", () => {
	// The long summary scrolls up out of the list, leaving the short one, which
	// runs 20px past its row.
	it("pulls the summaries back as the list scrolls", async () => {
		const graph = await openMessages(LONG, SHORT);
		wheelAt(graph, 50, { deltaX: 1000 });
		await tick();

		layOutSummaries(graph, { top: SUMMARY_ROW });
		listViewport(graph).dispatchEvent(new Event("scroll"));
		await tick();

		expect(summaryShifts(graph)[1]).toBe(20);
	});

	// Rows that show 250px of the 300px summary leave 50px to pan.
	it("pulls the summaries back as their rows widen", async () => {
		const list = observeListAt(600);
		const graph = await openMessages(LONG);
		wheelAt(graph, 50, { deltaX: 1000 });
		await tick();

		layOutSummaries(graph, { shown: 250 });
		await list.resize(900);

		expect(summaryShifts(graph)).toEqual([50]);
	});

	it("pulls the summaries back when the rows are replaced", async () => {
		host.seedCommits(commitsSaying([LONG]));
		host.seedResponse(
			"refresh_commit_graph",
			graphOf(commitsSaying([SHORT]), { revision: 2 }),
		);
		const { container, rerender } = openGraph({ refreshSignal: 0 });
		await repliesShown();
		layOutSummaries(container);
		wheelAt(container, 50, { deltaX: 1000 });
		await tick();

		await rerender({ refreshSignal: 1 });
		await repliesShown();
		layOutSummaries(container);
		await repliesShown();

		expect(summaryShifts(container)).toEqual([20]);
	});
});

describe("when the table scrolls sideways too", () => {
	it("takes the gesture while the summaries pan", async () => {
		const graph = await openMessages(LONG);
		scrollTableSideways(graph);

		const event = wheelAt(graph, 50, { deltaX: 30 });

		expect(event.defaultPrevented).toBe(true);
	});

	it("hands the gesture on to the table once the summaries reach their end", async () => {
		const graph = await openMessages(LONG);
		scrollTableSideways(graph);
		wheelAt(graph, 50, { deltaX: 1000 });
		await tick();

		const event = wheelAt(graph, 50, { deltaX: 10 });

		expect(event.defaultPrevented).toBe(false);
	});

	it("hands a swipe back toward the start on to the table while the summaries are at their start", async () => {
		const graph = await openMessages(LONG);
		scrollTableSideways(graph);

		const event = wheelAt(graph, 50, { deltaX: -10 });

		expect(event.defaultPrevented).toBe(false);
	});

	it("leaves the gesture to the table when every summary on screen fits", async () => {
		const graph = await openMessages(SHORT);
		layOutSummaries(graph, { shown: 200 });
		scrollTableSideways(graph);

		const event = wheelAt(graph, 50, { deltaX: 30 });
		await tick();

		expect({
			prevented: event.defaultPrevented,
			shifts: summaryShifts(graph),
		}).toEqual({ prevented: false, shifts: [0] });
	});
});

describe("the thumb a pan of the summaries shows", () => {
	beforeEach(() => {
		onTestFinished(trackScrollActivity(new FakeScheduler()));
	});

	it("appears as the summaries pan", async () => {
		const graph = await openMessages(LONG);

		wheelAt(graph, 50, { deltaX: 30 });

		expect(sidewaysThumb()).not.toBeNull();
	});

	it("moves the summaries to their end when it is dragged past its own", async () => {
		const graph = await openMessages(LONG);
		wheelAt(graph, 50, { deltaX: 30 });

		dragThumbPastItsEnd();
		await tick();

		expect(summaryShifts(graph)).toEqual([200]);
	});

	// With Graph one lane wide before it, Message runs from that lane's far edge for
	// its floor, and a pan at its end puts the thumb's far edge on Message's.
	it("lies under the Message column", async () => {
		showOneLaneBeforeMessage();
		const graph = await openMessages(LONG);

		wheelAt(graph, ONE_LANE + 10, { deltaX: 1000 });

		expect(sidewaysThumbEnd()).toBeCloseTo(
			TABLE_INSET_X + ONE_LANE + MESSAGE_FLOOR,
		);
	});
});
