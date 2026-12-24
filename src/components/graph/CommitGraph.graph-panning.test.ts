import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	doubleClickColumn,
	hideColumns,
	observeListAt,
} from "../../__tests__/helpers/graph-columns.js";
import { graphOf, TWO_COMMITS } from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import {
	dragThumbPastItsEnd,
	listViewport,
	scrollTableSideways,
	sidewaysThumb,
	sidewaysThumbEnd,
	wheelAt,
} from "../../__tests__/helpers/graph-panning.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { StoredColumnWidths } from "../../__tests__/helpers/stored-column-widths.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import { trackScrollActivity } from "../../lib/scroll/scrollbar-activity.js";

/** The width of a Graph column that shows one lane. */
const ONE_LANE = LANE_WIDTH + 2 * COLUMN_PADDING_X;

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

/** Opens a graph of `lanes` lanes in a Graph column the user made `graph` wide.
 *  Branch/Tag shows only when given a width, so without one the Graph column starts
 *  at the list's left edge. */
async function openLanes(
	lanes: number,
	widths: { graph?: number; ref?: number } = {},
): Promise<HTMLElement> {
	host.seedResponse(
		"get_commit_graph",
		graphOf(TWO_COMMITS, { max_columns: lanes }),
	);
	new StoredColumnWidths(host).set({ graph: ONE_LANE, ...widths });
	if (widths.ref === undefined) hideColumns(host, "ref");
	const { container } = openGraph();
	await repliesShown();

	return container;
}

function lanesOffset(container: HTMLElement): number {
	const transform =
		container.querySelector(".overlay-paths")?.getAttribute("transform") ?? "";
	const offset = /translate\((-?[\d.]+),/.exec(transform)?.[1];
	if (offset === undefined) {
		throw new Error(`no lanes offset in "${transform}"`);
	}

	return Number(offset);
}

describe("a sideways wheel over the Graph column", () => {
	it("pans the lanes", async () => {
		const graph = await openLanes(4);
		const before = lanesOffset(graph);

		wheelAt(graph, 5, { deltaX: 10 });
		await tick();

		expect(lanesOffset(graph)).toBe(before - 10);
	});

	it("leaves the lanes still when it lands past the column", async () => {
		const graph = await openLanes(4);
		const before = lanesOffset(graph);

		wheelAt(graph, ONE_LANE + 20, { deltaX: 10 });
		await tick();

		expect(lanesOffset(graph)).toBe(before);
	});

	// Scrolled a column past the Graph column, the point 5px in from the list's
	// edge is past it.
	it("finds the column where the scrolled table has carried it", async () => {
		const graph = await openLanes(4);
		listViewport(graph).scrollLeft = ONE_LANE + 16;
		const before = lanesOffset(graph);

		wheelAt(graph, 5, { deltaX: 10 });
		await tick();

		expect(lanesOffset(graph)).toBe(before);
	});

	// A trackpad drifts sideways as it scrolls down, and WebKit hands the page the
	// drift whole. Its own scrollers hold the swipe to its main axis.
	it.each([
		{ swipe: "a swipe down more than sideways", deltaX: 10, deltaY: 30 },
		{ swipe: "a swipe up more than sideways", deltaX: 10, deltaY: -30 },
		{ swipe: "a swipe as vertical as sideways", deltaX: 20, deltaY: 20 },
	])("leaves the lanes still under $swipe", async ({ deltaX, deltaY }) => {
		const graph = await openLanes(4);
		const before = lanesOffset(graph);

		wheelAt(graph, 5, { deltaX, deltaY });
		await tick();

		expect(lanesOffset(graph)).toBe(before);
	});

	// A 568px list lays its rows out in 560px, and a third of that, 186px, is the
	// most a fit gives forty lanes, so the refitted column still pans.
	it("is undone when the Graph divider is double-clicked", async () => {
		observeListAt(568);
		const graph = await openLanes(40, { graph: 100 });
		const start = lanesOffset(graph);
		wheelAt(graph, 5, { deltaX: 50 });
		await tick();

		await doubleClickColumn(graph, "graph");

		expect(lanesOffset(graph)).toBe(start);
	});
});

describe("when the table scrolls sideways too", () => {
	it("keeps the table still while the lanes pan", async () => {
		const graph = await openLanes(4);
		scrollTableSideways(graph);

		const event = wheelAt(graph, 5, { deltaX: 10 });

		expect(event.defaultPrevented).toBe(true);
	});

	it("keeps the list still under a swipe more sideways than vertical", async () => {
		const graph = await openLanes(4);
		scrollTableSideways(graph);

		wheelAt(graph, 5, { deltaX: 30, deltaY: 10 });

		expect(listViewport(graph).scrollTop).toBe(0);
	});

	it.each([
		{ swipe: "with no sideways part", deltaX: 0, deltaY: 30 },
		{ swipe: "more vertical than sideways", deltaX: 10, deltaY: 30 },
		{ swipe: "back past the lanes' start", deltaX: -10, deltaY: 0 },
	])("leaves a swipe $swipe to the table", async ({ deltaX, deltaY }) => {
		const graph = await openLanes(4);
		scrollTableSideways(graph);

		const event = wheelAt(graph, 5, { deltaX, deltaY });

		expect(event.defaultPrevented).toBe(false);
	});

	it("leaves the swipe to the table when the lanes fit their column", async () => {
		const graph = await openLanes(1);
		scrollTableSideways(graph);

		const event = wheelAt(graph, 5, { deltaX: 10 });

		expect(event.defaultPrevented).toBe(false);
	});

	// As a page takes over the scroll once a section inside it reaches its end
	// (João, 2026-09-23).
	it("hands the swipe on to the table once the lanes reach their end", async () => {
		const graph = await openLanes(4);
		scrollTableSideways(graph);
		wheelAt(graph, 5, { deltaX: 1000 });
		await tick();
		const end = lanesOffset(graph);

		const event = wheelAt(graph, 5, { deltaX: 10 });
		await tick();

		expect({
			prevented: event.defaultPrevented,
			lanes: lanesOffset(graph),
		}).toEqual({ prevented: false, lanes: end });
	});
});

describe("when the table fits the list", () => {
	// Nothing can scroll sideways under the pan, so the engine keeps the gesture
	// and scrolls the list down itself.
	it("leaves the gesture to the engine while the lanes pan", async () => {
		const graph = await openLanes(4);
		const before = lanesOffset(graph);

		const event = wheelAt(graph, 5, { deltaX: 30, deltaY: 10 });
		await tick();

		expect({
			prevented: event.defaultPrevented,
			lanes: lanesOffset(graph),
		}).toEqual({ prevented: false, lanes: before - 30 });
	});
});

describe("the thumb a pan of the lanes shows", () => {
	beforeEach(() => {
		onTestFinished(trackScrollActivity(new FakeScheduler()));
	});

	it("appears as the lanes pan", async () => {
		const graph = await openLanes(4);

		wheelAt(graph, 5, { deltaX: 10 });

		expect(sidewaysThumb()).not.toBeNull();
	});

	// A 100px column shows its lanes inside its insets, so over 40 lanes it pans
	// what they run past that, the most a thumb dragged past its track's end can
	// take it.
	it("pans the lanes to their end when it is dragged past its own", async () => {
		const graph = await openLanes(40, { graph: 100 });
		const start = lanesOffset(graph);
		wheelAt(graph, 5, { deltaX: 10 });

		dragThumbPastItsEnd();
		await tick();

		expect(lanesOffset(graph)).toBe(
			start - (40 * LANE_WIDTH - (100 - 2 * COLUMN_PADDING_X)),
		);
	});

	// Branch/Tag 100px wide puts the Graph column 100px into the table, and the
	// table scrolled 40px carries it to 60px from the list's edge. A pan to the
	// lanes' end puts the thumb's far edge on the column's. jsdom lays nothing out,
	// so the list is given a width to be seen in.
	it("lies under the Graph column wherever the table has scrolled it", async () => {
		const graph = await openLanes(4, { ref: 100 });
		const viewport = listViewport(graph);
		viewport.getBoundingClientRect = () =>
			({ left: 0, right: 700, bottom: 400, width: 700 }) as DOMRect;
		wheelAt(graph, 105, { deltaX: 1000 });

		viewport.scrollLeft = 40;
		viewport.dispatchEvent(new Event("scroll"));

		expect(sidewaysThumbEnd()).toBeCloseTo(TABLE_INSET_X + 60 + ONE_LANE);
	});
});
