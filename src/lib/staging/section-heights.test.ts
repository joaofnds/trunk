import { describe, expect, it } from "vitest";
import { ROW_HEIGHT } from "../chrome-heights.js";
import { divideHeight } from "./section-heights.js";

describe(divideHeight, () => {
	it("gives sections that all fit equal heights", () => {
		const sections = [
			{ height: 300, heightWithoutScroll: 200 },
			{ height: 300, heightWithoutScroll: 60 },
		];

		expect(divideHeight(sections, null)).toEqual([300, 300]);
	});

	it("gives a long list the height a short one has no use for", () => {
		const sections = [
			{ height: 300, heightWithoutScroll: 900 },
			{ height: 300, heightWithoutScroll: 100 },
		];

		expect(divideHeight(sections, null)).toEqual([500, 100]);
	});

	it("takes no more from a short list than a long one lacks", () => {
		const sections = [
			{ height: 300, heightWithoutScroll: 100 },
			{ height: 300, heightWithoutScroll: 350 },
		];

		expect(divideHeight(sections, null)).toEqual([250, 350]);
	});

	it("gives lists that both overflow equal heights", () => {
		const sections = [
			{ height: 500, heightWithoutScroll: 900 },
			{ height: 100, heightWithoutScroll: 700 },
		];

		expect(divideHeight(sections, null)).toEqual([300, 300]);
	});

	it("shares what a short list leaves over between two long ones", () => {
		const sections = [
			{ height: 200, heightWithoutScroll: 900 },
			{ height: 200, heightWithoutScroll: 900 },
			{ height: 200, heightWithoutScroll: 100 },
		];

		expect(divideHeight(sections, null)).toEqual([250, 250, 100]);
	});

	it("gives sections measured while hidden equal shares of the room they come back to", () => {
		const hidden = [
			{ height: 0, heightWithoutScroll: 900 },
			{ height: 0, heightWithoutScroll: 100 },
		];

		expect(divideHeight(hidden, null)).toEqual([1, 1]);
		expect(divideHeight(hidden, { index: 0, pointerOffset: 40 })).toEqual([
			1, 1,
		]);
	});

	describe("while the pointer is over a list", () => {
		const grown = [
			{ height: 500, heightWithoutScroll: 900 },
			{ height: 100, heightWithoutScroll: 200 },
		];

		it("moves an edge that stays below the pointer", () => {
			expect(divideHeight(grown, { index: 0, pointerOffset: 50 })).toEqual([
				400, 200,
			]);
		});

		it("leaves the row under the pointer in its list", () => {
			const lastRow = { index: 0, pointerOffset: 500 - 1.5 * ROW_HEIGHT };

			const [above, below] = divideHeight(grown, lastRow);

			expect(above).toBe(500 - 0.5 * ROW_HEIGHT);
			expect(below).toBe(100 + 0.5 * ROW_HEIGHT);
		});

		it("never lowers an edge to make room for the pointer's row", () => {
			expect(divideHeight(grown, { index: 0, pointerOffset: 495 })).toEqual([
				500, 100,
			]);
		});

		it("keeps the edge above the pointer where it is", () => {
			expect(divideHeight(grown, { index: 1, pointerOffset: 40 })).toEqual([
				500, 100,
			]);
		});
	});
});
