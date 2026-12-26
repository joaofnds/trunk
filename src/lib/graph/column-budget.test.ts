import { describe, expect, it } from "vitest";
import { measureGlyphs } from "../../__tests__/helpers/graph/pill-labels.js";
import {
	FIT_CAPS,
	MESSAGE_FIT,
	messageFit,
	shareBudget,
} from "./column-budget.js";
import { columnFloors } from "./column-content.js";
import { MESSAGE_FLOOR } from "./column-widths.js";

describe(messageFit, () => {
	it("asks for Message's fit while Message shows", () => {
		expect(messageFit({ message: true })).toBe(MESSAGE_FIT);
	});

	it("asks for nothing while Message is hidden", () => {
		expect(messageFit({ message: false })).toBe(0);
	});
});

describe(shareBudget, () => {
	const floors = columnFloors(measureGlyphs);
	const everyColumn = [
		"ref",
		"graph",
		"diff",
		"author",
		"date",
		"sha",
	] as const;
	const wanted = {
		ref: 100,
		graph: 60,
		diff: 96,
		author: 90,
		date: floors.date,
		sha: floors.sha,
	};
	const wantedTotal = Object.values(wanted).reduce((sum, w) => sum + w, 0);
	const roomy = { rowWidth: 1600, reserved: MESSAGE_FLOOR, messageFit: 0 };

	it("gives each column its fit when the row has room for them all", () => {
		expect(
			shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				...roomy,
			}),
		).toEqual(wanted);
	});

	it.each(["ref", "author"] as const)(
		"stops the %s fit at its cap",
		(column) => {
			const widths = shareBudget({
				floors,
				wanted: { ...wanted, [column]: 500 },
				fitted: everyColumn,
				...roomy,
			});

			expect(widths[column]).toBe(FIT_CAPS[column]);
		},
	);

	it("stops the graph fit at a third of the row", () => {
		const widths = shareBudget({
			floors,
			wanted: { ...wanted, graph: 500 },
			fitted: everyColumn,
			rowWidth: 900,
			reserved: 0,
			messageFit: 0,
		});

		expect(widths.graph).toBe(300);
	});

	it("raises a fit narrower than its column's floor to that floor", () => {
		const widths = shareBudget({
			floors,
			wanted: { ...wanted, ref: floors.ref - 10 },
			fitted: everyColumn,
			...roomy,
		});

		expect(widths.ref).toBe(floors.ref);
	});

	it("lays out only the columns it is given", () => {
		const widths = shareBudget({
			floors,
			wanted,
			fitted: ["ref", "graph"],
			...roomy,
		});

		expect(widths).toEqual({ ref: 100, graph: 60 });
	});

	describe("when the fits overrun the budget", () => {
		const yieldOrder = ["author", "diff", "ref", "graph"] as const;

		it.each(
			yieldOrder.map((column, i) => [column, yieldOrder.slice(0, i)] as const),
		)(
			"takes from %s only once the columns ahead of it are at their floors",
			(column, ahead) => {
				const spare = ahead.reduce((sum, c) => sum + wanted[c] - floors[c], 0);
				const budget = wantedTotal - spare - 1;

				const widths = shareBudget({
					floors,
					wanted,
					fitted: everyColumn,
					rowWidth: 1600,
					reserved: 1600 - budget,
					messageFit: 0,
				});

				expect(widths).toEqual({
					...wanted,
					...Object.fromEntries(ahead.map((c) => [c, floors[c]])),
					[column]: wanted[column] - 1,
				});
			},
		);

		it("holds every column at its floor when even the floors overrun", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				rowWidth: 1600,
				reserved: 1590,
				messageFit: 0,
			});

			expect(widths).toEqual(floors);
		});
	});

	describe("when the fits leave Message less than its fit", () => {
		const exactFit = 1600 - wantedTotal;

		it("narrows Author toward its avatar first", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				...roomy,
				messageFit: exactFit + 10,
			});

			expect(widths).toEqual({ ...wanted, author: wanted.author - 10 });
		});

		it("takes nothing more for it once Author is at its avatar", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				...roomy,
				messageFit: exactFit + 500,
			});

			expect(widths).toEqual({ ...wanted, author: floors.author });
		});

		it("leaves Author alone for a user width the row still has room for", () => {
			const widths = shareBudget({
				floors,
				wanted,
				fitted: everyColumn,
				rowWidth: 1600,
				reserved: exactFit,
				messageFit: exactFit,
			});

			expect(widths).toEqual(wanted);
		});
	});

	describe("while the list is unmeasured", () => {
		it("applies the pixel caps alone", () => {
			const widths = shareBudget({
				floors,
				wanted: { ...wanted, ref: 500, graph: 900 },
				fitted: everyColumn,
				rowWidth: 0,
				reserved: MESSAGE_FLOOR,
				messageFit: 0,
			});

			expect(widths).toEqual({ ...wanted, ref: FIT_CAPS.ref, graph: 900 });
		});
	});
});
