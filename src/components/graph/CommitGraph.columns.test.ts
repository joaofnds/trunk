import { fireEvent, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	columnHeader,
	columnWidth,
	dragColumn,
	headerCell,
	hideColumns,
	pressOnColumn,
	renderedWidth,
	resizeHandle,
	SIZED_COLUMNS,
	sizedTotal,
} from "../../__tests__/helpers/graph-columns.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { listViewport } from "../../__tests__/helpers/graph-panning.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";

/** The narrowest the Graph column gets, which shows one lane. */
const GRAPH_FLOOR = LANE_WIDTH + 2 * COLUMN_PADDING_X;

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

async function openColumns(): Promise<HTMLElement> {
	const { container } = openGraph();
	await repliesShown();

	return container;
}

describe("a column's handle", () => {
	it.each([
		{ column: "ref", side: "-right-1" },
		{ column: "graph", side: "-right-1" },
		{ column: "diff", side: "-left-1" },
		{ column: "author", side: "-left-1" },
		{ column: "date", side: "-left-1" },
		{ column: "sha", side: "-left-1" },
	])("sits on $column's own edge at $side", async ({ column, side }) => {
		const graph = await openColumns();

		expect(resizeHandle(graph, column)).toHaveClass(side);
	});

	it("stays on the column a hidden SHA leaves last", async () => {
		hideColumns(host, "sha");

		const graph = await openColumns();

		expect(resizeHandle(graph, "date")).toHaveClass("-left-1");
	});

	// The handle belongs to the cell it is drawn on, not to whatever follows it.
	it("resizes its column with both neighbours hidden", async () => {
		hideColumns(host, "diff", "sha");
		const graph = await openColumns();
		const before = columnWidth(graph, "author");

		await dragColumn(graph, "author", -40);

		expect(columnWidth(graph, "author")).toBe(before + 40);
	});

	// Message takes what the sized columns leave, so a column left of it moves at
	// its right edge and one right of it at its left edge.
	it.each([
		{ column: "ref", awayFromMiddle: 60 },
		{ column: "graph", awayFromMiddle: 60 },
		{ column: "diff", awayFromMiddle: -60 },
		{ column: "author", awayFromMiddle: -60 },
		{ column: "date", awayFromMiddle: -60 },
		{ column: "sha", awayFromMiddle: -60 },
	])(
		"widens $column by a drag away from its middle",
		async ({ column, awayFromMiddle }) => {
			const graph = await openColumns();
			const before = columnWidth(graph, column);

			await dragColumn(graph, column, awayFromMiddle);

			expect(columnWidth(graph, column)).toBe(before + 60);
		},
	);

	// A user width has a floor and no ceiling.
	it.each([
		{ column: "ref", awayFromMiddle: 500 },
		{ column: "author", awayFromMiddle: -500 },
		{ column: "graph", awayFromMiddle: 500 },
	])(
		"widens $column as far as the pointer goes",
		async ({ column, awayFromMiddle }) => {
			const graph = await openColumns();
			const before = columnWidth(graph, column);

			await dragColumn(graph, column, awayFromMiddle);

			expect(columnWidth(graph, column)).toBe(before + 500);
		},
	);

	it("shrinks the graph column to a single lane", async () => {
		const graph = await openColumns();

		await dragColumn(graph, "graph", -500);

		expect(columnWidth(graph, "graph")).toBe(GRAPH_FLOOR);
	});

	it.each([
		{ column: "graph", widen: 60, key: "ArrowRight", step: 8 },
		{ column: "graph", widen: 60, key: "ArrowLeft", step: -8 },
		{ column: "author", widen: -60, key: "ArrowRight", step: -8 },
		{ column: "author", widen: -60, key: "ArrowLeft", step: 8 },
	])(
		"moves the edge of $column a step the way $key points",
		async ({ column, widen, key, step }) => {
			const graph = await openColumns();
			await dragColumn(graph, column, widen);
			const before = columnWidth(graph, column);

			await pressOnColumn(graph, column, key);

			expect(columnWidth(graph, column)).toBe(before + step);
		},
	);

	it("stops a key at the floor a drag stops the column at", async () => {
		const graph = await openColumns();
		await dragColumn(graph, "graph", -500);

		await pressOnColumn(graph, "graph", "ArrowLeft");

		expect(columnWidth(graph, "graph")).toBe(GRAPH_FLOOR);
	});

	it("names the column it resizes and states its width and floor", async () => {
		const graph = await openColumns();
		await dragColumn(graph, "graph", -500);
		await dragColumn(graph, "graph", 40);

		const handle = within(headerCell(graph, "graph")).getByRole("slider", {
			name: "Resize Graph column",
		});

		expect(handle).toHaveAttribute("aria-valuenow", `${GRAPH_FLOOR + 40}`);
		expect(handle).toHaveAttribute("aria-valuemin", `${GRAPH_FLOOR}`);
		expect(handle).not.toHaveAttribute("aria-valuemax");
	});
});

describe("a column's header", () => {
	it("shows its word when the column fits it", async () => {
		const graph = await openColumns();

		expect(headerCell(graph, "author")).toHaveTextContent("Author");
	});

	// The word would otherwise be clipped mid-glyph by the cell's overflow.
	it("swaps the word for an icon once the column is narrower than it", async () => {
		const graph = await openColumns();

		await dragColumn(graph, "author", 500);

		const author = headerCell(graph, "author");
		expect(author).not.toHaveTextContent("Author");
		expect(author.querySelector("svg")).not.toBeNull();
	});

	it("names the column for assistive tech when only the icon shows", async () => {
		const graph = await openColumns();

		await dragColumn(graph, "author", 500);

		expect(headerCell(graph, "author")).toHaveAttribute("title", "Author");
	});
});

// Header and rows are sibling flex containers, and they line up only while both
// read one width per column. A cell holding its own copy moves apart from the
// other the first time the two are written differently.
describe("the header and the rows beneath it", () => {
	function rowCell(container: HTMLElement, column: string): HTMLElement {
		const cell = container.querySelector<HTMLElement>(
			`[data-testid=commit-row] [data-column=${column}]`,
		);
		if (!cell) throw new Error(`no row cell for "${column}"`);

		return cell;
	}

	// Message takes what the sized columns leave, so without a floor a narrow list
	// squeezes the commit subject to nothing.
	it("hold Message at its floor", async () => {
		const graph = await openColumns();

		expect({
			header: headerCell(graph, "message").style.minWidth,
			row: rowCell(graph, "message").style.minWidth,
		}).toEqual({ header: `${MESSAGE_FLOOR}px`, row: `${MESSAGE_FLOOR}px` });
	});

	it.each(SIZED_COLUMNS)(
		"size the %s column from one declaration on the list root",
		async (column) => {
			const graph = await openColumns();
			const root = graph.querySelector("[role=listbox]") as HTMLElement;

			root.style.setProperty(`--column-${column}-width`, "177px");

			expect({
				header: columnWidth(graph, column),
				row: renderedWidth(rowCell(graph, column)),
			}).toEqual({ header: 177, row: 177 });
		},
	);

	it.each(["message", ...SIZED_COLUMNS])(
		"inset the %s column by the same space, so its label stands over its content",
		async (column) => {
			const graph = await openColumns();

			expect({
				header: headerCell(graph, column).style.padding,
				row: rowCell(graph, column).style.padding,
			}).toEqual({
				header: `0px ${COLUMN_PADDING_X}px`,
				row: `0px ${COLUMN_PADDING_X}px`,
			});
		},
	);

	// Past the list's width the row is laid out at this, and the surplus scrolls
	// sideways.
	it("are laid out at least as wide as the sized columns and Message's floor", async () => {
		const graph = await openColumns();

		const content = graph.querySelector(".virtual-list-content") as HTMLElement;

		expect(Number.parseFloat(content.style.minWidth)).toBeCloseTo(
			sizedTotal(graph) + MESSAGE_FLOOR + 2 * TABLE_INSET_X,
			5,
		);
	});

	it("scroll sideways together", async () => {
		const graph = await openColumns();

		listViewport(graph).scrollLeft = 120;
		await fireEvent.scroll(listViewport(graph));

		expect(columnHeader(graph).scrollLeft).toBe(120);
	});
});
