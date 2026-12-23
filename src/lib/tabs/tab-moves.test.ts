import { describe, expect, it } from "vitest";
import {
	folded,
	grouped,
	membersOf,
	order,
	stripOf,
} from "../../__tests__/helpers/tab-strips.js";
import { canMoveTab, moveTab } from "./tab-moves.js";

describe("moveTab", () => {
	it("swaps two ungrouped tabs", () => {
		const strip = stripOf("a", "b", "c");

		expect(order(moveTab(strip, "a", 1))).toEqual(["b", "a", "c"]);
	});

	it("moves a tab along its own group", () => {
		const strip = grouped(["a", "b", "c"], { work: ["a", "b", "c"] });

		const moved = moveTab(strip, "b", 1);

		expect(order(moved)).toEqual(["a", "c", "b"]);
		expect(membersOf(moved)).toEqual({ work: ["a", "c", "b"] });
	});

	it.each([
		{ edge: "right", tab: "c", step: 1 as const, left: ["b"] },
		{ edge: "left", tab: "b", step: -1 as const, left: ["c"] },
	])(
		"takes a tab at the group's $edge edge out without moving it",
		({ tab, step, left }) => {
			const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

			const moved = moveTab(strip, tab, step);

			expect(order(moved)).toEqual(["a", "b", "c", "d"]);
			expect(membersOf(moved)).toEqual({ work: left });
		},
	);

	it("takes a tab at the strip's own edge out of its group", () => {
		const strip = grouped(["a", "b"], { work: ["a", "b"] });

		expect(membersOf(moveTab(strip, "b", 1))).toEqual({ work: ["a"] });
	});

	it("deletes the group its last tab steps out of", () => {
		const strip = grouped(["a", "b"], { work: ["a"] });

		expect(moveTab(strip, "a", 1).groups).toEqual([]);
	});

	it.each([
		{ side: "left", tab: "a", step: 1 as const, members: ["a", "b", "c"] },
		{ side: "right", tab: "d", step: -1 as const, members: ["b", "c", "d"] },
	])(
		"puts an ungrouped tab on an open group's $side into it without moving it",
		({ tab, step, members }) => {
			const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

			const moved = moveTab(strip, tab, step);

			expect(order(moved)).toEqual(["a", "b", "c", "d"]);
			expect(membersOf(moved)).toEqual({ work: members });
		},
	);

	it.each([
		{ tab: "a", step: 1 as const, after: ["b", "c", "a", "d"] },
		{ tab: "d", step: -1 as const, after: ["a", "d", "b", "c"] },
	])("moves $tab past the whole of a folded group", ({ tab, step, after }) => {
		const strip = folded(
			grouped(["a", "b", "c", "d"], { work: ["b", "c"] }),
			"work",
		);

		const moved = moveTab(strip, tab, step);

		expect(order(moved)).toEqual(after);
		expect(membersOf(moved)).toEqual({ work: ["b", "c"] });
	});
});

describe("canMoveTab", () => {
	it.each([
		{ tab: "a", step: -1 as const },
		{ tab: "b", step: 1 as const },
	])(
		"refuses to move ungrouped $tab past the strip's edge",
		({ tab, step }) => {
			expect(canMoveTab(stripOf("a", "b"), tab, step)).toBe(false);
		},
	);

	it("lets a grouped tab at the strip's edge step out of its group", () => {
		const strip = grouped(["a", "b"], { work: ["a", "b"] });

		expect(canMoveTab(strip, "b", 1)).toBe(true);
	});

	it("refuses to move a tab the strip does not hold", () => {
		expect(canMoveTab(stripOf("a", "b"), "closed", 1)).toBe(false);
	});
});
