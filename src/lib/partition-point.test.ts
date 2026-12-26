import { describe, expect, it } from "vitest";
import { partitionPoint } from "./partition-point.js";

describe("partitionPoint", () => {
	it.each([
		{ items: [], count: 0 },
		{ items: [5], count: 0 },
		{ items: [1], count: 1 },
		{ items: [5, 6, 7, 8, 9], count: 0 },
		{ items: [1, 2, 3, 6, 7, 8, 9], count: 3 },
		{ items: [1, 2, 3, 4, 6, 7, 8, 9], count: 4 },
		{ items: [0, 1, 2, 3, 4], count: 5 },
	])("counts $count items below 5 in $items", ({ items, count }) => {
		expect(partitionPoint(items, (item) => item < 5)).toBe(count);
	});

	it("asks about few of the items of a long list", () => {
		const asked: number[] = [];

		partitionPoint(
			new Uint32Array(1_000_000).map((_, index) => index),
			(item) => {
				asked.push(item);
				return item < 700_000;
			},
		);

		expect(asked.length).toBeLessThanOrEqual(20);
	});
});
