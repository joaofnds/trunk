import { describe, expect, it } from "vitest";
import { itemAt, lastItem } from "./item-at.js";

describe("itemAt", () => {
	it("returns the item at the index", () => {
		expect(itemAt(["a", "b", "c"], 1)).toBe("b");
	});

	it("returns an item that is null", () => {
		expect(itemAt([null], 0)).toBeNull();
	});

	it.each([-1, 2])(
		"names the list's length and the index %i when no item is there",
		(index) => {
			expect(() => itemAt(["a", "b"], index)).toThrow(
				new RangeError(`no item at index ${index} of a list of 2`),
			);
		},
	);
});

describe("lastItem", () => {
	it("returns the last item", () => {
		expect(lastItem(["a", "b", "c"])).toBe("c");
	});

	it("throws for an empty list", () => {
		expect(() => lastItem([])).toThrow(RangeError);
	});
});
