import { fireEvent, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import { listViewport } from "../../__tests__/helpers/graph/graph-panning.js";
import { rowCell } from "../../__tests__/helpers/graph/row-cell.js";
import {
	columnHeader,
	columnsHiding,
	columnWidth,
	dragColumn,
	headerCell,
	pressOnColumn,
	renderedWidth,
	resizeHandle,
	SIZED_COLUMNS,
	sizedTotal,
} from "../../__tests__/helpers/graph-columns.js";
import { LIST_CONTENT } from "../../__tests__/helpers/list-parts.js";
import { openReadGraph } from "../../__tests__/helpers/open-graph.js";
import { stubTextWidth } from "../../__tests__/helpers/text-canvas.js";
import { headerMinWidths } from "../../lib/graph/column-content.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import CommitGraph from "./CommitGraph.svelte";

const GRAPH_FLOOR = LANE_WIDTH + 2 * COLUMN_PADDING_X;

beforeEach(() => {
	GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
	describe("a column's handle", () => {
		it.each([
			{ column: "ref", side: "-right-1" },
			{ column: "graph", side: "-right-1" },
			{ column: "diff", side: "-left-1" },
			{ column: "author", side: "-left-1" },
			{ column: "date", side: "-left-1" },
			{ column: "sha", side: "-left-1" },
		])("sits on $column's own edge at $side", async ({ column, side }) => {
			const { container } = await openReadGraph();

			expect(resizeHandle(container, column)).toHaveClass(side);
		});

		it("stays on the column a hidden SHA leaves last", async () => {
			const { container } = await openReadGraph({
				columnVisibility: columnsHiding("sha"),
			});

			expect(resizeHandle(container, "date")).toHaveClass("-left-1");
		});

		it("resizes its column with both neighbours hidden", async () => {
			const { container } = await openReadGraph({
				columnVisibility: columnsHiding("diff", "sha"),
			});
			const before = columnWidth(container, "author");

			await dragColumn(container, "author", -40);

			expect(columnWidth(container, "author")).toBe(before + 40);
		});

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
				const { container } = await openReadGraph();
				const before = columnWidth(container, column);

				await dragColumn(container, column, awayFromMiddle);

				expect(columnWidth(container, column)).toBe(before + 60);
			},
		);

		it.each([
			{ column: "ref", awayFromMiddle: 500 },
			{ column: "author", awayFromMiddle: -500 },
			{ column: "graph", awayFromMiddle: 500 },
		])(
			"widens $column as far as the pointer goes",
			async ({ column, awayFromMiddle }) => {
				const { container } = await openReadGraph();
				const before = columnWidth(container, column);

				await dragColumn(container, column, awayFromMiddle);

				expect(columnWidth(container, column)).toBe(before + 500);
			},
		);

		it("shrinks the graph column to a single lane", async () => {
			const { container } = await openReadGraph();

			await dragColumn(container, "graph", -500);

			expect(columnWidth(container, "graph")).toBe(GRAPH_FLOOR);
		});

		it.each([
			{ column: "graph", widen: 60, key: "ArrowRight", step: 8 },
			{ column: "graph", widen: 60, key: "ArrowLeft", step: -8 },
			{ column: "author", widen: -60, key: "ArrowRight", step: -8 },
			{ column: "author", widen: -60, key: "ArrowLeft", step: 8 },
		])(
			"moves the edge of $column a step the way $key points",
			async ({ column, widen, key, step }) => {
				const { container } = await openReadGraph();
				await dragColumn(container, column, widen);
				const before = columnWidth(container, column);

				await pressOnColumn(container, column, key);

				expect(columnWidth(container, column)).toBe(before + step);
			},
		);

		it("stops a key at the floor a drag stops the column at", async () => {
			const { container } = await openReadGraph();
			await dragColumn(container, "graph", -500);

			await pressOnColumn(container, "graph", "ArrowLeft");

			expect(columnWidth(container, "graph")).toBe(GRAPH_FLOOR);
		});

		it("names the column it resizes and states its width and floor", async () => {
			const { container } = await openReadGraph();
			await dragColumn(container, "graph", -500);
			await dragColumn(container, "graph", 40);

			const handle = within(headerCell(container, "graph")).getByRole(
				"slider",
				{
					name: "Resize Graph column",
				},
			);

			expect(handle).toHaveAttribute("aria-valuenow", `${GRAPH_FLOOR + 40}`);
			expect(handle).toHaveAttribute("aria-valuemin", `${GRAPH_FLOOR}`);
			expect(handle).not.toHaveAttribute("aria-valuemax");
		});
	});

	describe("a column's header", () => {
		it("shows its word when the column fits it", async () => {
			const { container } = await openReadGraph();

			const word = within(headerCell(container, "author")).getByText("Author");
			expect(word).not.toHaveClass("sr-only");
		});

		it("keeps its word at exactly the width the word needs", async () => {
			const { container } = await openReadGraph();
			const spare =
				columnWidth(container, "author") -
				headerMinWidths(stubTextWidth).author;

			await dragColumn(container, "author", spare);

			const word = within(headerCell(container, "author")).getByText("Author");
			expect(word).not.toHaveClass("sr-only");
		});

		it("swaps the word for an icon once the column is narrower than it", async () => {
			const { container } = await openReadGraph();

			await dragColumn(container, "author", 500);

			const author = headerCell(container, "author");
			expect(within(author).getByText("Author")).toHaveClass("sr-only");
			expect(author.querySelector("svg")).not.toBeNull();
		});

		it("names the column for assistive tech when only the icon shows", async () => {
			const { container } = await openReadGraph();

			await dragColumn(container, "author", 500);

			expect(headerCell(container, "author")).toHaveAttribute(
				"data-tooltip",
				"Author",
			);
		});
	});

	describe("the header and the rows beneath it", () => {
		it("hold Message at its floor", async () => {
			const { container } = await openReadGraph();

			expect({
				header: headerCell(container, "message").style.minWidth,
				row: rowCell(container, "message").style.minWidth,
			}).toEqual({ header: `${MESSAGE_FLOOR}px`, row: `${MESSAGE_FLOOR}px` });
		});

		it.each(SIZED_COLUMNS)(
			"size the %s column from one declaration on the list root",
			async (column) => {
				const { container } = await openReadGraph();
				const root = container.querySelector("[role=listbox]") as HTMLElement;

				root.style.setProperty(`--column-${column}-width`, "177px");

				expect({
					header: columnWidth(container, column),
					row: renderedWidth(rowCell(container, column)),
				}).toEqual({ header: 177, row: 177 });
			},
		);

		it.each(["message", ...SIZED_COLUMNS])(
			"inset the %s column by the same space, so its label stands over its content",
			async (column) => {
				const { container } = await openReadGraph();

				expect({
					header: headerCell(container, column).style.padding,
					row: rowCell(container, column).style.padding,
				}).toEqual({
					header: `0px ${COLUMN_PADDING_X}px`,
					row: `0px ${COLUMN_PADDING_X}px`,
				});
			},
		);

		it("are laid out at least as wide as the sized columns and Message's floor", async () => {
			const { container } = await openReadGraph();

			const content = container.querySelector(LIST_CONTENT) as HTMLElement;

			expect(Number.parseFloat(content.style.minWidth)).toBeCloseTo(
				sizedTotal(container) + MESSAGE_FLOOR + 2 * TABLE_INSET_X,
				5,
			);
		});

		it("scroll sideways together", async () => {
			const { container } = await openReadGraph();

			listViewport(container).scrollLeft = 120;
			await fireEvent.scroll(listViewport(container));

			expect(columnHeader(container).scrollLeft).toBe(120);
		});
	});
});
