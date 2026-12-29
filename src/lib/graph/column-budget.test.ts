import { describe, expect, it } from "vitest";
import { measureGlyphs } from "../../__tests__/helpers/graph/pill-labels.js";
import {
	FIT_CAPS,
	MESSAGE_FIT,
	MESSAGE_KEPT,
	MESSAGE_WHOLE,
	shareBudget,
} from "./column-budget.js";
import {
	columnFloors,
	graphTargetWidth,
	headerMinWidths,
} from "./column-content.js";
import { SIZED_COLUMNS } from "./column-widths.js";

const LONG_SUMMARY = MESSAGE_WHOLE + 200;

describe(shareBudget, () => {
	const floors = columnFloors(measureGlyphs);
	const diffHeaderWordWidth = headerMinWidths(measureGlyphs).diff;
	const wanted = {
		ref: 100,
		graph: graphTargetWidth(6),
		diff: 96,
		author: 90,
		date: floors.date,
		sha: floors.sha,
	};
	const stops = { ...floors, graph: graphTargetWidth(3) };
	const wantedTotal = Object.values(wanted).reduce((sum, w) => sum + w, 0);
	const every = {
		wanted,
		shown: SIZED_COLUMNS,
		userWidths: {},
		longestSummaryWidth: 0,
		messageKept: MESSAGE_KEPT,
		floors,
		diffHeaderWordWidth,
	};

	it("gives each column its fit when the row has room for them all", () => {
		expect(shareBudget({ ...every, rowWidth: 1600 })).toEqual(wanted);
	});

	it("stops the graph fit at a third of the row", () => {
		const widths = shareBudget({
			...every,
			wanted: { ...wanted, graph: 500 },
			rowWidth: 900,
			messageKept: 0,
		});

		expect(widths.graph).toBe(300);
	});

	it("raises a fit narrower than its column's floor to that floor", () => {
		const widths = shareBudget({
			...every,
			wanted: { ...wanted, ref: floors.ref - 10 },
			rowWidth: 1600,
		});

		expect(widths.ref).toBe(floors.ref);
	});

	it("lays out only the columns shown", () => {
		const widths = shareBudget({
			...every,
			shown: ["ref", "graph"],
			rowWidth: 1600,
		});

		expect(widths).toEqual({ ref: wanted.ref, graph: wanted.graph });
	});

	describe.each([
		["ref", FIT_CAPS.ref],
		["author", FIT_CAPS.author],
	] as const)("for %s content wider than its cap", (column, cap) => {
		const long = { ...every, wanted: { ...wanted, [column]: 500 } };
		const capped = wantedTotal - wanted[column] + cap;

		it("stops the fit at the cap while Message has no room to spare", () => {
			const widths = shareBudget({
				...long,
				rowWidth: capped + MESSAGE_WHOLE,
				longestSummaryWidth: LONG_SUMMARY,
			});

			expect(widths[column]).toBe(cap);
		});

		it("widens the fit by what Message has no use for", () => {
			const widths = shareBudget({
				...long,
				rowWidth: capped + MESSAGE_WHOLE + 25,
				longestSummaryWidth: LONG_SUMMARY,
			});

			expect(widths[column]).toBe(cap + 25);
		});

		it("widens the fit past short summaries sooner", () => {
			const widths = shareBudget({
				...long,
				rowWidth: capped + 200 + 25,
				longestSummaryWidth: 200,
			});

			expect(widths[column]).toBe(cap + 25);
		});

		it("stops at the content however wide the row is", () => {
			const widths = shareBudget({
				...long,
				rowWidth: 5000,
				longestSummaryWidth: LONG_SUMMARY,
			});

			expect(widths[column]).toBe(500);
		});
	});

	describe("when the fits overrun the budget", () => {
		const yieldOrder = ["author", "diff", "ref", "graph"] as const;

		it.each(
			yieldOrder.map((column, i) => [column, yieldOrder.slice(0, i)] as const),
		)(
			"takes from %s only once the columns ahead of it have no more to give",
			(column, ahead) => {
				const spare = ahead.reduce((sum, c) => sum + wanted[c] - stops[c], 0);
				const budget = wantedTotal - spare - 1;

				const widths = shareBudget({
					...every,
					rowWidth: 1600,
					messageKept: 1600 - budget,
				});

				expect(widths).toEqual({
					...wanted,
					...Object.fromEntries(ahead.map((c) => [c, stops[c]])),
					[column]: wanted[column] - 1,
				});
			},
		);

		it("holds the graph at three lanes and the others at their floors when even those overrun", () => {
			const widths = shareBudget({
				...every,
				rowWidth: 1600,
				messageKept: 1590,
			});

			expect(widths).toEqual({ ...floors, graph: graphTargetWidth(3) });
		});

		it("leaves a graph the row caps under three lanes at that cap", () => {
			expect(shareBudget({ ...every, rowWidth: 150 }).graph).toBe(50);
		});

		it("holds a graph of fewer lanes at the lanes it has", () => {
			const widths = shareBudget({
				...every,
				wanted: { ...wanted, graph: graphTargetWidth(2) },
				rowWidth: 1600,
				messageKept: 1590,
			});

			expect(widths.graph).toBe(graphTargetWidth(2));
		});
	});

	describe("when the fits leave Message less than its summaries need", () => {
		const diffGives = wanted.diff - diffHeaderWordWidth;

		it("narrows Diff first", () => {
			const widths = shareBudget({
				...every,
				rowWidth: wantedTotal + 290,
				longestSummaryWidth: 300,
			});

			expect(widths).toEqual({ ...wanted, diff: wanted.diff - 10 });
		});

		it("narrows Author once Diff has only its header word's width", () => {
			const widths = shareBudget({
				...every,
				rowWidth: wantedTotal + 300 - diffGives - 10,
				longestSummaryWidth: 300,
			});

			expect(widths).toEqual({
				...wanted,
				diff: diffHeaderWordWidth,
				author: wanted.author - 10,
			});
		});

		it("takes nothing more once Author is at its avatar", () => {
			const widths = shareBudget({
				...every,
				rowWidth: wantedTotal + 200 - diffGives,
				longestSummaryWidth: 300,
			});

			expect(widths).toEqual({
				...wanted,
				diff: diffHeaderWordWidth,
				author: floors.author,
			});
		});

		it("asks for no more than Message's fit for a longer summary", () => {
			const widths = shareBudget({
				...every,
				rowWidth: wantedTotal + MESSAGE_FIT,
				longestSummaryWidth: LONG_SUMMARY,
			});

			expect(widths).toEqual(wanted);
		});
	});

	describe("beside a width the user chose", () => {
		it("leaves that column to the user", () => {
			const widths = shareBudget({
				...every,
				userWidths: { diff: 300 },
				rowWidth: 1600,
			});

			expect(widths).toEqual({
				ref: wanted.ref,
				graph: wanted.graph,
				author: wanted.author,
				date: wanted.date,
				sha: wanted.sha,
			});
		});

		it.each([
			["narrower", 60],
			["wider", 300],
		] as const)(
			"keeps the other fits where they were for a %s one the row has room for",
			(_, diff) => {
				const crowded = {
					...every,
					wanted: { ...wanted, ref: 500 },
					rowWidth: wantedTotal + 700,
					longestSummaryWidth: LONG_SUMMARY,
				};
				const { diff: _fit, ...others } = shareBudget(crowded);

				expect(shareBudget({ ...crowded, userWidths: { diff } })).toEqual(
					others,
				);
			},
		);

		it("narrows the other fits once it leaves them too little", () => {
			const widths = shareBudget({
				...every,
				userWidths: {
					diff: 1600 - MESSAGE_KEPT - wantedTotal + wanted.diff + 10,
				},
				rowWidth: 1600,
			});

			expect(widths.author).toBe(wanted.author - 10);
		});
	});

	describe("while the list is unmeasured", () => {
		it("applies the pixel caps alone", () => {
			const widths = shareBudget({
				...every,
				wanted: { ...wanted, ref: 500, graph: 900 },
				rowWidth: 0,
				longestSummaryWidth: LONG_SUMMARY,
			});

			expect(widths).toEqual({ ...wanted, ref: FIT_CAPS.ref, graph: 900 });
		});
	});
});
