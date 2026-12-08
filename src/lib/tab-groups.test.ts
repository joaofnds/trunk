import { describe, expect, it } from "vitest";
import {
	activeAfterClose,
	activeAfterFold,
	addToGroup,
	addToNewGroup,
	canMoveTab,
	closeFailed,
	closeGroup,
	closeTabs,
	dropGroup,
	dropTab,
	firstShownBesides,
	forgetGroup,
	type LaneColor,
	moveTab,
	recolorGroup,
	removeTab,
	renameGroup,
	reopenGroup,
	repair,
	reveal,
	type StripItem,
	stripItems,
	type TabStrip,
	toggleFold,
	ungroup,
} from "./tab-groups.js";

interface Tab {
	readonly id: string;
}

function stripOf(...ids: string[]): TabStrip<Tab> {
	return { tabs: ids.map((id) => ({ id })), groups: [], closed: [] };
}

function order(strip: TabStrip<Tab>): string[] {
	return strip.tabs.map(({ id }) => id);
}

function membersOf(strip: TabStrip<Tab>): Record<string, readonly string[]> {
	return Object.fromEntries(
		strip.groups.map(({ id, members }) => [id, members]),
	);
}

function folded(strip: TabStrip<Tab>, groupId: string): TabStrip<Tab> {
	return toggleFold(strip, groupId);
}

function grouped(
	ids: readonly string[],
	groups: Record<string, readonly string[]>,
): TabStrip<Tab> {
	return {
		tabs: ids.map((id) => ({ id })),
		groups: Object.entries(groups).map(([id, members], index) => ({
			id,
			name: id,
			color: (index % 8) as LaneColor,
			folded: false,
			members,
		})),
		closed: [],
	};
}

describe("addToNewGroup", () => {
	it("gathers the tab into an unnamed group in the first lane color", () => {
		const strip = stripOf("atlas", "zephyr");

		const result = addToNewGroup(strip, "atlas", "work", []);

		expect(result.groups).toEqual([
			{ id: "work", name: "", color: 0, folded: false, members: ["atlas"] },
		]);
	});

	it("gives the next new group the next lane color", () => {
		const strip = addToNewGroup(
			stripOf("atlas", "zephyr"),
			"atlas",
			"work",
			[],
		);

		const result = addToNewGroup(strip, "zephyr", "play", []);

		expect(result.groups[1].color).toBe(1);
	});

	it("takes the first lane color no group holds", () => {
		const strip = recolorGroup(
			grouped(["a", "b", "c"], { work: ["a"], play: ["b"] }),
			"work",
			2,
		);

		const result = addToNewGroup(strip, "c", "home", []);

		expect(result.groups[2].color).toBe(0);
	});

	it("skips the colors machines keep", () => {
		const strip = grouped(["a", "b"], { work: ["a"] });

		const result = addToNewGroup(strip, "b", "home", [1, 2]);

		expect(result.groups[1].color).toBe(3);
	});

	it("takes the first lane color again when all eight are in use", () => {
		const ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
		const strip = grouped(
			ids,
			Object.fromEntries(ids.slice(0, 8).map((id) => [`group-${id}`, [id]])),
		);

		const regrouped = addToNewGroup(strip, "i", "ninth", []);

		expect(regrouped.groups[8].color).toBe(0);
	});

	it("skips the colors closed groups keep", () => {
		const strip = closeGroup(grouped(["a", "b"], { work: ["a"] }), "work");

		const added = addToNewGroup(strip, "b", "new", []);

		expect(added.groups.map(({ color }) => color)).toEqual([1]);
	});

	describe("when the tab sits inside another group's run", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b", "c"] });

		it("moves the tab out past the end of that run", () => {
			const regrouped = addToNewGroup(strip, "b", "play", []);

			expect(order(regrouped)).toEqual(["a", "c", "b", "d"]);
			expect(membersOf(regrouped)).toEqual({ work: ["a", "c"], play: ["b"] });
		});
	});

	describe("when the tab is the last of its group", () => {
		it("deletes the group it left", () => {
			const strip = grouped(["a", "b"], { work: ["a"] });

			const regrouped = addToNewGroup(strip, "a", "play", []);

			expect(membersOf(regrouped)).toEqual({ play: ["a"] });
		});
	});
});

describe("addToGroup", () => {
	it("moves the tab to the end of the group's run", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		const regrouped = addToGroup(strip, "a", "work");

		expect(order(regrouped)).toEqual(["b", "c", "a", "d"]);
		expect(membersOf(regrouped)).toEqual({ work: ["b", "c", "a"] });
	});

	it("takes the tab out of the group it was in", () => {
		const strip = grouped(["a", "b", "c", "d"], {
			work: ["a", "b"],
			play: ["c", "d"],
		});

		const regrouped = addToGroup(strip, "a", "play");

		expect(order(regrouped)).toEqual(["b", "c", "d", "a"]);
		expect(membersOf(regrouped)).toEqual({
			work: ["b"],
			play: ["c", "d", "a"],
		});
	});
});

describe("ungroup", () => {
	it("leaves every tab open where it was", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const ungrouped = ungroup(strip, "work");

		expect(ungrouped).toEqual({ tabs: strip.tabs, groups: [], closed: [] });
	});
});

describe("renameGroup", () => {
	it("gives the group its new name", () => {
		const strip = grouped(["a"], { work: ["a"] });

		const renamed = renameGroup(strip, "work", "Billing");

		expect(renamed.groups[0].name).toBe("Billing");
	});
});

describe("recolorGroup", () => {
	it("gives the group its new color", () => {
		const strip = grouped(["a"], { work: ["a"] });

		const recolored = recolorGroup(strip, "work", 5);

		expect(recolored.groups[0].color).toBe(5);
	});
});

describe("toggleFold", () => {
	it("folds an open group", () => {
		const strip = grouped(["a"], { work: ["a"] });

		expect(toggleFold(strip, "work").groups[0].folded).toBe(true);
	});

	it("unfolds a folded group", () => {
		const strip = toggleFold(grouped(["a"], { work: ["a"] }), "work");

		expect(toggleFold(strip, "work").groups[0].folded).toBe(false);
	});
});

describe("activeAfterFold", () => {
	it("keeps the active tab when it sits outside the folding group", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(activeAfterFold(strip, "work", "a")).toBe("a");
	});

	it("activates the nearest tab to the right of the group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		expect(activeAfterFold(strip, "work", "b")).toBe("d");
	});

	it("activates the nearest tab to the left when none sits to the right", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(activeAfterFold(strip, "work", "c")).toBe("a");
	});

	it("passes over the tabs of groups already folded", () => {
		const strip = folded(
			grouped(["a", "b", "c", "d"], { work: ["a", "b"], play: ["c"] }),
			"play",
		);

		expect(activeAfterFold(strip, "work", "a")).toBe("d");
	});

	it("activates a tab inside another open group", () => {
		const strip = grouped(["a", "b"], { work: ["a"], play: ["b"] });

		expect(activeAfterFold(strip, "work", "a")).toBe("b");
	});

	describe("when every other tab sits in a folded group", () => {
		it("has no tab to activate", () => {
			const strip = folded(
				grouped(["a", "b"], { work: ["a"], play: ["b"] }),
				"play",
			);

			expect(activeAfterFold(strip, "work", "a")).toBeNull();
		});
	});
});

describe("reveal", () => {
	it("unfolds the folded group holding the tab", () => {
		const strip = folded(grouped(["a", "b"], { work: ["a"] }), "work");

		expect(reveal(strip, "a").groups[0].folded).toBe(false);
	});

	it("leaves the strip as it is for an ungrouped tab", () => {
		const strip = folded(grouped(["a", "b"], { work: ["a"] }), "work");

		expect(reveal(strip, "b")).toEqual(strip);
	});
});

describe("activeAfterClose", () => {
	it("activates the tab to the right of the closing tab", () => {
		const strip = stripOf("a", "b", "c");

		expect(activeAfterClose(strip, "b")).toBe("c");
	});

	it("passes over the tabs of a folded group", () => {
		const strip = folded(
			grouped(["a", "b", "c", "d", "e"], { work: ["c", "d"] }),
			"work",
		);

		expect(activeAfterClose(strip, "b")).toBe("e");
	});

	it("activates the nearest tab to the left when none shows to the right", () => {
		const strip = folded(grouped(["a", "b", "c"], { work: ["c"] }), "work");

		expect(activeAfterClose(strip, "b")).toBe("a");
	});

	it("keeps to the closing tab's own group before leaving it", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		expect(activeAfterClose(strip, "c")).toBe("b");
	});

	describe("when every other tab sits in a folded group", () => {
		it("activates the tab that takes the closing tab's place", () => {
			const strip = folded(
				grouped(["a", "b", "c"], { work: ["b", "c"] }),
				"work",
			);

			expect(activeAfterClose(strip, "a")).toBe("b");
		});
	});

	describe("when it is the only tab", () => {
		it("has no tab to activate", () => {
			expect(activeAfterClose(stripOf("a"), "a")).toBeNull();
		});
	});
});

describe("firstShownBesides", () => {
	it("picks the first tab no folded group hides", () => {
		const strip = folded(
			grouped(["a", "b", "c", "d"], { work: ["a", "b"] }),
			"work",
		);

		expect(firstShownBesides(strip, "d")).toBe("c");
	});

	describe("when every other tab sits in a folded group", () => {
		it("picks the tab that takes the closing tab's place", () => {
			const strip = folded(
				grouped(["a", "b", "c"], { work: ["b", "c"] }),
				"work",
			);

			expect(firstShownBesides(strip, "a")).toBe("b");
		});
	});
});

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

describe("repair", () => {
	it("gathers a split group after its first member", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "c"] });

		const repaired = repair(strip);

		expect(order(repaired)).toEqual(["a", "c", "b", "d"]);
		expect(membersOf(repaired)).toEqual({ work: ["a", "c"] });
	});

	it("lists members in the order their tabs stand", () => {
		const strip = grouped(["a", "b"], { work: ["b", "a"] });

		expect(membersOf(repair(strip))).toEqual({ work: ["a", "b"] });
	});

	it("drops members whose tabs are gone", () => {
		const strip = grouped(["a", "b"], { work: ["a", "gone"] });

		expect(membersOf(repair(strip))).toEqual({ work: ["a"] });
	});

	it("deletes a group left with no tabs", () => {
		const strip = grouped(["a"], { work: ["gone"] });

		expect(repair(strip).groups).toEqual([]);
	});

	it("keeps a tab listed by two groups in the first of them", () => {
		const strip = grouped(["a", "b"], { work: ["a"], play: ["a", "b"] });

		expect(membersOf(repair(strip))).toEqual({ work: ["a"], play: ["b"] });
	});

	it("leaves a sound strip as it is", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(repair(strip)).toEqual(strip);
	});

	describe("with closed groups", () => {
		function shut(after: string | null, id = "shut") {
			return { id, name: id, color: 5 as const, after, tabs: [{ id: "x" }] };
		}

		it("moves a closed chip saved inside a run to the run's end", () => {
			const strip = {
				...grouped(["a", "b", "c"], { work: ["a", "b"] }),
				closed: [shut("a")],
			};

			expect(stripItems(repair(strip))).toEqual([
				chip("work"),
				tab("a"),
				tab("b"),
				closedChip("shut"),
				tab("c"),
			]);
		});

		it("puts a closed chip whose item is gone at the strip's end", () => {
			const strip = { ...stripOf("a", "b"), closed: [shut("gone")] };

			expect(stripItems(repair(strip))).toEqual([
				tab("a"),
				tab("b"),
				closedChip("shut"),
			]);
		});

		it("shows closed chips saved after one item one after another", () => {
			const strip = {
				...stripOf("a", "b"),
				closed: [shut("a", "one"), shut("a", "two")],
			};

			expect(stripItems(repair(strip))).toEqual([
				tab("a"),
				closedChip("one"),
				closedChip("two"),
				tab("b"),
			]);
		});

		it("drops a closed group that holds no tabs", () => {
			const strip = {
				...stripOf("a"),
				closed: [{ ...shut("a"), tabs: [] }],
			};

			expect(repair(strip).closed).toEqual([]);
		});

		it("leaves sound closed groups as they are", () => {
			const strip = { ...stripOf("a", "b"), closed: [shut("a")] };

			expect(repair(strip)).toEqual(strip);
		});
	});
});

describe("closeGroup", () => {
	it("keeps the group, holding its tabs, where its chip stood", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		const closed = closeGroup(strip, "work");

		expect(closed).toEqual({
			tabs: [{ id: "a" }, { id: "d" }],
			groups: [],
			closed: [
				{
					id: "work",
					name: "work",
					color: 0,
					after: "a",
					tabs: [{ id: "b" }, { id: "c" }],
				},
			],
		});
	});

	it("puts the closed group at the strip's start when the group led it", () => {
		const strip = grouped(["a", "b", "c"], { work: ["a", "b"] });

		expect(closeGroup(strip, "work").closed[0].after).toBeNull();
	});
});

describe("removeTab", () => {
	it("takes the tab out of its group", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const removed = removeTab(strip, "b");

		expect({ order: order(removed), groups: membersOf(removed) }).toEqual({
			order: ["a", "c"],
			groups: { work: ["c"] },
		});
	});

	it("deletes the group whose last tab it takes", () => {
		const strip = grouped(["a", "b"], { work: ["b"] });

		expect(removeTab(strip, "b").groups).toEqual([]);
	});

	it("leaves a closed chip where it stood when the tab before it goes", () => {
		const strip = closeGroup(grouped(["a", "b", "c"], { work: ["b"] }), "work");

		expect(stripItems(removeTab(strip, "a"))).toEqual([
			closedChip("work"),
			tab("c"),
		]);
	});
});

describe("closeTabs", () => {
	it("keeps each group it empties as a closed group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		const closed = closeTabs(strip, ["a", "b", "c"]);

		expect({
			items: stripItems(closed),
			tabs: closed.closed.map(({ tabs }) => tabs.map(({ id }) => id)),
		}).toEqual({
			items: [closedChip("work"), tab("d")],
			tabs: [["b", "c"]],
		});
	});

	it("leaves a group it only thins open", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const closed = closeTabs(strip, ["a", "b"]);

		expect({ groups: membersOf(closed), closed: closed.closed }).toEqual({
			groups: { work: ["c"] },
			closed: [],
		});
	});
});

describe("beside a closed chip", () => {
	/** a, [work], c, d */
	const strip = closeGroup(
		grouped(["a", "b", "c", "d"], { work: ["b"] }),
		"work",
	);

	it("lands a tab dropped just before the chip before it", () => {
		const dropped = dropTab(strip, "d", tab("a"), closedChip("work"));

		expect(stripItems(dropped)).toEqual([
			tab("a"),
			tab("d"),
			closedChip("work"),
			tab("c"),
		]);
	});

	it("lands a tab dropped just after the chip after it", () => {
		const dropped = dropTab(strip, "d", closedChip("work"), tab("c"));

		expect(stripItems(dropped)).toEqual([
			tab("a"),
			closedChip("work"),
			tab("d"),
			tab("c"),
		]);
	});

	it("keeps the chip in place when the tab before it is dragged away", () => {
		const dropped = dropTab(strip, "a", tab("c"), tab("d"));

		expect(stripItems(dropped)).toEqual([
			closedChip("work"),
			tab("c"),
			tab("a"),
			tab("d"),
		]);
	});

	it.each([
		{ side: "before", previous: tab("a"), next: closedChip("work") },
		{ side: "after", previous: closedChip("work"), next: tab("c") },
	])(
		"lands a group dropped just $side the chip on that side",
		({ side, previous, next }) => {
			const twoGroups = closeGroup(
				grouped(["a", "b", "c", "d"], { work: ["b"], play: ["d"] }),
				"work",
			);

			const dropped = dropGroup(twoGroups, "play", previous, next);

			const play = [chip("play"), tab("d")];
			expect(stripItems(dropped)).toEqual(
				side === "before"
					? [tab("a"), ...play, closedChip("work"), tab("c")]
					: [tab("a"), closedChip("work"), ...play, tab("c")],
			);
		},
	);

	it.each([
		{
			name: "c",
			step: -1 as const,
			after: [tab("a"), tab("c"), closedChip("work"), tab("d")],
		},
		{
			name: "a",
			step: 1 as const,
			after: [closedChip("work"), tab("a"), tab("c"), tab("d")],
		},
	])(
		"steps $name over the chip on a move by $step",
		({ name, step, after }) => {
			expect(stripItems(moveTab(strip, name, step))).toEqual(after);
		},
	);

	it("lets a tab step left over a chip at the strip's start", () => {
		const leading = removeTab(strip, "a");

		expect(canMoveTab(leading, "c", -1)).toBe(true);
	});

	it("keeps the chip after a group's run when a tab joins the group", () => {
		const behind = closeGroup(
			grouped(["a", "b", "c", "d"], { play: ["b"], work: ["c"] }),
			"work",
		);

		expect(stripItems(addToGroup(behind, "d", "play"))).toEqual([
			tab("a"),
			chip("play"),
			tab("b"),
			tab("d"),
			closedChip("work"),
		]);
	});
});

describe("reopenGroup", () => {
	/** a, [work: b c], d, with work closed */
	const strip = closeGroup(
		grouped(["a", "b", "c", "d"], { work: ["b", "c"] }),
		"work",
	);

	it("opens the group's tabs where its chip stood, under its name and color", () => {
		const reopened = reopenGroup(strip, "work", [{ id: "b" }, { id: "c" }]);

		expect(reopened).toEqual(
			grouped(["a", "b", "c", "d"], { work: ["b", "c"] }),
		);
	});

	it("moves a tab already open into the group", () => {
		const reopened = reopenGroup(strip, "work", [{ id: "b" }, { id: "d" }]);

		expect({ order: order(reopened), groups: membersOf(reopened) }).toEqual({
			order: ["a", "b", "d"],
			groups: { work: ["b", "d"] },
		});
	});

	it("takes a tab it moves in out of the group it was in", () => {
		const elsewhere = { ...strip, groups: grouped([], { play: ["d"] }).groups };

		const reopened = reopenGroup(elsewhere, "work", [{ id: "d" }]);

		expect(membersOf(reopened)).toEqual({ work: ["d"] });
	});
});

describe("closeFailed", () => {
	it("takes a tab that failed to open out of a group that keeps others", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const failed = closeFailed(strip, "b", [{ id: "b" }]);

		expect({ order: order(failed), groups: membersOf(failed) }).toEqual({
			order: ["a", "c"],
			groups: { work: ["c"] },
		});
	});

	it("closes the group when its last tab fails, holding every tab that failed", () => {
		const strip = grouped(["a", "c"], { work: ["c"] });

		const failed = closeFailed(strip, "c", [{ id: "b" }, { id: "c" }]);

		expect({
			items: stripItems(failed),
			tabs: failed.closed[0]?.tabs,
		}).toEqual({
			items: [tab("a"), closedChip("work")],
			tabs: [{ id: "b" }, { id: "c" }],
		});
	});
});

describe("forgetGroup", () => {
	it("removes a closed group, leaving the chips after it in place", () => {
		const strip = closeGroup(
			closeGroup(
				grouped(["a", "b", "c", "d"], { work: ["b"], play: ["c"] }),
				"play",
			),
			"work",
		);

		expect(stripItems(forgetGroup(strip, "work"))).toEqual([
			tab("a"),
			closedChip("play"),
			tab("d"),
		]);
	});
});

const tab = (id: string) => ({ kind: "tab" as const, id });
const chip = (id: string) => ({ kind: "chip" as const, id });
const closedChip = (id: string) => ({ kind: "closed" as const, id });

describe("stripItems", () => {
	it("leads each group's tabs with its chip", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(stripItems(strip)).toEqual([
			tab("a"),
			chip("work"),
			tab("b"),
			tab("c"),
		]);
	});

	it("shows a closed group's chip after the item before it", () => {
		const strip = closeGroup(grouped(["a", "b", "c"], { work: ["b"] }), "work");

		expect(stripItems(strip)).toEqual([tab("a"), closedChip("work"), tab("c")]);
	});

	it("keeps a closed chip after a group that closes after it", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b"], play: ["c"] });

		const closed = closeGroup(closeGroup(strip, "play"), "work");

		expect(stripItems(closed)).toEqual([
			tab("a"),
			closedChip("work"),
			closedChip("play"),
			tab("d"),
		]);
	});

	it("shows a folded group as its chip alone", () => {
		const strip = folded(
			grouped(["a", "b", "c"], { work: ["b", "c"] }),
			"work",
		);

		expect(stripItems(strip)).toEqual([tab("a"), chip("work")]);
	});
});

describe("dropTab", () => {
	it("moves an ungrouped tab between ungrouped tabs", () => {
		const strip = stripOf("a", "b", "c");

		expect(order(dropTab(strip, "a", tab("b"), tab("c")))).toEqual([
			"b",
			"a",
			"c",
		]);
	});

	it("moves a tab to the front of the strip", () => {
		const strip = grouped(["a", "b", "c"], { work: ["a", "b"] });

		const dropped = dropTab(strip, "c", null, chip("work"));

		expect(order(dropped)).toEqual(["c", "a", "b"]);
		expect(membersOf(dropped)).toEqual({ work: ["a", "b"] });
	});

	it("puts a tab dropped inside a group's run into the group", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const dropped = dropTab(strip, "a", tab("b"), tab("c"));

		expect(order(dropped)).toEqual(["b", "a", "c"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "a", "c"] });
	});

	it("puts a tab dropped just after an open group's chip at its head", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const dropped = dropTab(strip, "a", chip("work"), tab("b"));

		expect(order(dropped)).toEqual(["a", "b", "c"]);
		expect(membersOf(dropped)).toEqual({ work: ["a", "b", "c"] });
	});

	it("places a tab dropped after a folded chip past the whole group", () => {
		const strip = folded(
			grouped(["a", "b", "c"], { work: ["b", "c"] }),
			"work",
		);

		const dropped = dropTab(strip, "a", chip("work"), null);

		expect(order(dropped)).toEqual(["b", "c", "a"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "c"] });
	});

	it("keeps a member dropped at the end of its own run in the group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b", "c"] });

		const dropped = dropTab(strip, "a", tab("c"), tab("d"));

		expect(order(dropped)).toEqual(["b", "c", "a", "d"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "c", "a"] });
	});

	it("takes a member dropped past its run out of the group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b", "c"] });

		const dropped = dropTab(strip, "a", tab("d"), null);

		expect(order(dropped)).toEqual(["b", "c", "d", "a"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "c"] });
	});

	it("leaves a group's lone tab dropped back behind its chip where it was", () => {
		const strip = grouped(["a", "b"], { work: ["b"] });

		expect(dropTab(strip, "b", chip("work"), null)).toEqual(strip);
	});

	it("deletes the group whose last tab is dragged out", () => {
		const strip = grouped(["a", "b"], { work: ["a"] });

		expect(dropTab(strip, "a", tab("b"), null).groups).toEqual([]);
	});
});

describe("dropGroup", () => {
	it("moves the whole group after the tab it was dropped behind", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b"] });

		const dropped = dropGroup(strip, "work", tab("d"), null);

		expect(order(dropped)).toEqual(["c", "d", "a", "b"]);
		expect(membersOf(dropped)).toEqual({ work: ["a", "b"] });
	});

	it("moves the whole group to the front", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(order(dropGroup(strip, "work", null, tab("a")))).toEqual([
			"b",
			"c",
			"a",
		]);
	});

	it("moves a group dropped inside another group's run past that run", () => {
		const strip = grouped(["a", "b", "c", "d"], {
			work: ["a"],
			play: ["b", "c", "d"],
		});

		const dropped = dropGroup(strip, "work", tab("b"), tab("c"));

		expect(order(dropped)).toEqual(["b", "c", "d", "a"]);
	});

	it("leaves a group in place when its chip is dropped among its own tabs", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		expect(dropGroup(strip, "work", tab("b"), tab("c"))).toEqual(strip);
	});

	it("moves a group dropped after a folded chip past that group", () => {
		const strip = folded(
			grouped(["a", "b", "c"], { work: ["a"], play: ["b", "c"] }),
			"play",
		);

		expect(order(dropGroup(strip, "work", chip("play"), null))).toEqual([
			"b",
			"c",
			"a",
		]);
	});
});

describe("a group's run", () => {
	const ids = ["a", "b", "c", "d", "e", "f", "g"];
	const runs = { work: ["b", "c", "d"], play: ["f", "g"] };
	const strips = {
		open: grouped(ids, runs),
		folded: folded(grouped(ids, runs), "play"),
		lone: grouped(ids, { work: ["b"], play: ["f", "g"] }),
		closed: withClosedChips(ids, runs),
	};

	function slots(strip: TabStrip<Tab>, moving: StripItem) {
		const items = stripItems(strip).filter(
			(item) => item.kind !== moving.kind || item.id !== moving.id,
		);
		return [null, ...items].map((previous, index) => ({
			previous,
			next: items[index] ?? null,
		}));
	}

	const operations = Object.entries(strips).flatMap(([state, strip]) => [
		...ids.flatMap((id) => [
			{ name: `${state}: move ${id} left`, run: () => moveTab(strip, id, -1) },
			{ name: `${state}: move ${id} right`, run: () => moveTab(strip, id, 1) },
			{ name: `${state}: close ${id}`, run: () => removeTab(strip, id) },
			{
				name: `${state}: add ${id} to a new group`,
				run: () => addToNewGroup(strip, id, "new", []),
			},
			...strip.groups.map((group) => ({
				name: `${state}: add ${id} to ${group.id}`,
				run: () => addToGroup(strip, id, group.id),
			})),
			...slots(strip, tab(id)).map(({ previous, next }) => ({
				name: `${state}: drop ${id} after ${previous?.id ?? "the start"}`,
				run: () => dropTab(strip, id, previous, next),
			})),
		]),
		...strip.groups.flatMap((group) => [
			...slots(strip, chip(group.id)).map(({ previous, next }) => ({
				name: `${state}: drop ${group.id} after ${previous?.id ?? "the start"}`,
				run: () => dropGroup(strip, group.id, previous, next),
			})),
			{
				name: `${state}: close ${group.id}`,
				run: () => closeGroup(strip, group.id),
			},
		]),
		...strip.closed.map((group) => ({
			name: `${state}: forget ${group.id}`,
			run: () => forgetGroup(strip, group.id),
		})),
	]);

	it.each(operations)("stays whole after $name", ({ run }) => {
		const result = run();

		expect(brokenRuns(result)).toEqual([]);
	});

	it.each(operations)(
		"shows each closed chip once, outside every run, after $name",
		({ run }) => {
			const result = run();

			expect(strayClosedChips(result)).toEqual([]);
		},
	);

	const dropsInPlace = Object.entries(strips).flatMap(([state, strip]) => {
		const items = stripItems(strip);
		const dragged = items.filter(({ kind }) => kind !== "closed");
		return dragged.map((item) => ({
			name: `${state}: ${item.kind} ${item.id}`,
			strip,
			run: () => {
				const at = items.indexOf(item);
				const previous = items[at - 1] ?? null;
				const next = items[at + 1] ?? null;
				return item.kind === "chip"
					? dropGroup(strip, item.id, previous, next)
					: dropTab(strip, item.id, previous, next);
			},
		}));
	});

	it.each(dropsInPlace)(
		"stays as it was when the $name is dropped where it stood",
		({ strip, run }) => {
			expect(run()).toEqual(strip);
		},
	);
});

/** The tabs `ids` with the runs over them, and closed chips at the strip's
 *  start, between two tabs, right after a run and two in a row. */
function withClosedChips(
	ids: readonly string[],
	runs: Record<string, readonly string[]>,
): TabStrip<Tab> {
	const [first, ...rest] = ids;
	const lastRun = Object.values(runs).at(-1) ?? [];
	const withShut = [
		"lead",
		first,
		"shut",
		...rest.filter((id) => !lastRun.includes(id)),
		"lost",
		"also",
		...lastRun,
	];
	const shut = {
		lead: ["lead"],
		shut: ["shut"],
		lost: ["lost"],
		also: ["also"],
	};
	const strip = grouped(withShut, { ...runs, ...shut });

	return Object.keys(shut).reduce(
		(closed, groupId) => closeGroup(closed, groupId),
		strip,
	);
}

/** The closed groups the strip does not show exactly once, or shows inside
 *  an open group's run. */
function strayClosedChips(strip: TabStrip<Tab>): string[] {
	const items = stripItems(strip);
	const shown = items.filter(({ kind }) => kind === "closed");
	const inside = items.filter(
		(item, index) =>
			item.kind === "closed" &&
			strip.groups.some(
				({ members, folded }) =>
					!folded &&
					members.includes(items[index - 1]?.id ?? "") &&
					members.includes(items[index + 1]?.id ?? ""),
			),
	);

	return strip.closed
		.filter(
			({ id }) =>
				shown.filter((item) => item.id === id).length !== 1 ||
				inside.some((item) => item.id === id),
		)
		.map(({ id }) => id);
}

function brokenRuns(strip: TabStrip<Tab>): string[] {
	const positions = strip.tabs.map(({ id }) => id);
	const held = strip.groups.flatMap(({ members }) => members);
	return strip.groups
		.filter(({ members }) => {
			const at = members.map((id) => positions.indexOf(id));
			return (
				members.length === 0 ||
				at.includes(-1) ||
				members.some((id) => held.indexOf(id) !== held.lastIndexOf(id)) ||
				at.some((position, index) => position !== at[0] + index)
			);
		})
		.map(({ id }) => id);
}
