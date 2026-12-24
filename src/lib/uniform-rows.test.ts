import { describe, expect, it } from "vitest";
import { distanceInto, rowsWithin } from "./uniform-rows.js";

describe("rowsWithin", () => {
	it("takes in the rows the band cuts at either edge", () => {
		expect(
			rowsWithin({ top: 25, bottom: 65 }, { rowHeight: 20, count: 100 }),
		).toEqual({
			start: 1,
			end: 4,
		});
	});

	it("leaves out a row that only touches an edge of the band", () => {
		expect(
			rowsWithin({ top: 20, bottom: 60 }, { rowHeight: 20, count: 100 }),
		).toEqual({
			start: 1,
			end: 3,
		});
	});

	it("stops at the ends of the list", () => {
		expect(
			rowsWithin({ top: -50, bottom: 5000 }, { rowHeight: 20, count: 10 }),
		).toEqual({
			start: 0,
			end: 10,
		});
	});

	it("keeps the last row for a band past the end", () => {
		expect(
			rowsWithin({ top: 900, bottom: 1000 }, { rowHeight: 20, count: 10 }),
		).toEqual({
			start: 9,
			end: 10,
		});
	});

	it("keeps one row for a band with no height", () => {
		expect(
			rowsWithin({ top: 0, bottom: 0 }, { rowHeight: 20, count: 10 }),
		).toEqual({
			start: 0,
			end: 1,
		});
	});

	it("takes no row from an empty list", () => {
		expect(
			rowsWithin({ top: 0, bottom: 100 }, { rowHeight: 20, count: 0 }),
		).toEqual({
			start: 0,
			end: 0,
		});
	});
});

describe("distanceInto", () => {
	const open = { top: 100, bottom: 300 };

	it("goes back to the top of a row above the band", () => {
		expect(distanceInto({ open, row: { top: 40, bottom: 60 } })).toBe(-60);
	});

	it("goes on to the bottom of a row below the band", () => {
		expect(distanceInto({ open, row: { top: 290, bottom: 310 } })).toBe(10);
	});

	it("goes nowhere for a row the band holds whole", () => {
		expect(distanceInto({ open, row: { top: 100, bottom: 120 } })).toBe(0);
	});
});
