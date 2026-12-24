import { describe, expect, it } from "vitest";
import { partitionPoint } from "./partition-point.js";

describe("partitionPoint", () => {
	const passing = (count: number) => (index: number) => index < count;

	it.each([
		{ length: 0, count: 0 },
		{ length: 1, count: 0 },
		{ length: 1, count: 1 },
		{ length: 7, count: 0 },
		{ length: 7, count: 3 },
		{ length: 8, count: 4 },
		{ length: 8, count: 8 },
	])("counts $count of $length entries that pass", ({ length, count }) => {
		expect(partitionPoint(length, passing(count))).toBe(count);
	});

	it("asks about few of the entries of a long list", () => {
		const asked: number[] = [];

		partitionPoint(1_000_000, (index) => {
			asked.push(index);
			return index < 700_000;
		});

		expect(asked.length).toBeLessThanOrEqual(20);
	});
});
