import { describe, expect, it } from "vitest";
import {
	folded,
	grouped,
	membersOf,
	order,
	places,
	stripOf,
	withClosedChips,
} from "../../__tests__/helpers/tab-strips.js";
import { canMoveGroup, canMoveTab, moveGroup, moveTab } from "./tab-moves.js";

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

describe("moveGroup", () => {
	const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

	it.each([
		{ side: "left", step: -1 as const, after: ["b", "c", "a", "d"] },
		{ side: "right", step: 1 as const, after: ["a", "d", "b", "c"] },
	])(
		"takes the group's tabs past an ungrouped tab on the $side",
		({ step, after }) => {
			const moved = moveGroup(strip, "work", step);

			expect(order(moved)).toEqual(after);
			expect(membersOf(moved)).toEqual({ work: ["b", "c"] });
		},
	);

	it("keeps a folded group folded", () => {
		const moved = moveGroup(folded(strip, "work"), "work", 1);

		expect(order(moved)).toEqual(["a", "d", "b", "c"]);
		expect(moved.groups[0].folded).toBe(true);
	});

	it.each([
		{ name: "work", step: 1 as const },
		{ name: "play", step: -1 as const },
	])(
		"takes $name past the whole of the open group beside it",
		({ name, step }) => {
			const strip = grouped(["a", "b", "c", "d"], {
				work: ["a", "b"],
				play: ["c", "d"],
			});

			const moved = moveGroup(strip, name, step);

			expect(order(moved)).toEqual(["c", "d", "a", "b"]);
			expect(membersOf(moved)).toEqual(membersOf(strip));
		},
	);

	it("steps over closed groups' chips one at a time", () => {
		const strip = withClosedChips(["a", "b", "c", "d"], { work: ["c", "d"] });

		const once = moveGroup(strip, "work", -1);
		const twice = moveGroup(once, "work", -1);
		const back = moveGroup(moveGroup(twice, "work", 1), "work", 1);

		expect(places(strip)).toEqual([
			...["[lead]", "a", "[shut]", "b", "[lost]", "[also]"],
			...["(work)", "c", "d"],
		]);
		expect(places(once)).toEqual([
			...["[lead]", "a", "[shut]", "b", "[lost]"],
			...["(work)", "c", "d", "[also]"],
		]);
		expect(places(twice)).toEqual([
			...["[lead]", "a", "[shut]", "b"],
			...["(work)", "c", "d", "[lost]", "[also]"],
		]);
		expect(places(back)).toEqual(places(strip));
	});

	it("leaves a closed group's chip where it stood when it steps past a tab", () => {
		const strip = withClosedChips(["a", "b", "c", "d"], { work: ["b", "c"] });
		const beforeB = moveGroup(moveGroup(strip, "work", -1), "work", -1);

		expect(places(moveGroup(beforeB, "work", -1))).toEqual([
			...["[lead]", "a", "[shut]"],
			...["(work)", "b", "c", "d", "[lost]", "[also]"],
		]);
	});
});

describe("canMoveGroup", () => {
	const strip = grouped(["a", "b", "c"], { work: ["a", "b"], play: ["c"] });

	it.each([
		{ name: "work", step: -1 as const },
		{ name: "play", step: 1 as const },
	])("refuses to move $name past the strip's edge", ({ name, step }) => {
		expect(canMoveGroup(strip, name, step)).toBe(false);
	});

	it("lets the first group step past a closed group's chip", () => {
		const strip = withClosedChips(["a", "b"], { work: ["a"], play: ["b"] });

		expect(canMoveGroup(strip, "work", -1)).toBe(true);
	});

	it("refuses to move a group the strip does not hold", () => {
		expect(canMoveGroup(strip, "closed", 1)).toBe(false);
	});
});
