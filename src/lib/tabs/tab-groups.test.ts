import { describe, expect, it } from "vitest";
import {
	closedChip,
	folded,
	grouped,
	membersOf,
	order,
	stripOf,
	tab,
} from "../../__tests__/helpers/tab-strips.js";
import { closeGroup } from "./closed-groups.js";
import {
	addToGroup,
	addToNewGroup,
	recolorGroup,
	removeTab,
	renameGroup,
	reveal,
	toggleFold,
	ungroup,
} from "./tab-groups.js";
import { stripItems } from "./tab-strip.js";

describe("addToNewGroup", () => {
	it("gathers the tab into an unnamed group in the first lane color", () => {
		const strip = stripOf("atlas", "zephyr");

		const result = addToNewGroup(
			strip,
			{ tabId: "atlas", groupId: "work" },
			[],
		);

		expect(result.groups).toEqual([
			{ id: "work", name: "", color: 0, folded: false, members: ["atlas"] },
		]);
	});

	it("gives the next new group the next lane color", () => {
		const strip = addToNewGroup(
			stripOf("atlas", "zephyr"),
			{ tabId: "atlas", groupId: "work" },
			[],
		);

		const result = addToNewGroup(
			strip,
			{ tabId: "zephyr", groupId: "play" },
			[],
		);

		expect(result.groups[1].color).toBe(1);
	});

	it("takes the first lane color no group holds", () => {
		const strip = recolorGroup(
			grouped(["a", "b", "c"], { work: ["a"], play: ["b"] }),
			"work",
			2,
		);

		const result = addToNewGroup(strip, { tabId: "c", groupId: "home" }, []);

		expect(result.groups[2].color).toBe(0);
	});

	it("skips the colors machines keep", () => {
		const strip = grouped(["a", "b"], { work: ["a"] });

		const result = addToNewGroup(
			strip,
			{ tabId: "b", groupId: "home" },
			[1, 2],
		);

		expect(result.groups[1].color).toBe(3);
	});

	it("takes the first lane color again when all eight are in use", () => {
		const ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
		const strip = grouped(
			ids,
			Object.fromEntries(ids.slice(0, 8).map((id) => [`group-${id}`, [id]])),
		);

		const regrouped = addToNewGroup(
			strip,
			{ tabId: "i", groupId: "ninth" },
			[],
		);

		expect(regrouped.groups[8].color).toBe(0);
	});

	it("skips the colors closed groups keep", () => {
		const strip = closeGroup(grouped(["a", "b"], { work: ["a"] }), "work");

		const added = addToNewGroup(strip, { tabId: "b", groupId: "new" }, []);

		expect(added.groups.map(({ color }) => color)).toEqual([1]);
	});

	describe("when the tab sits inside another group's run", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b", "c"] });

		it("moves the tab out past the end of that run", () => {
			const regrouped = addToNewGroup(
				strip,
				{ tabId: "b", groupId: "play" },
				[],
			);

			expect(order(regrouped)).toEqual(["a", "c", "b", "d"]);
			expect(membersOf(regrouped)).toEqual({ work: ["a", "c"], play: ["b"] });
		});
	});

	describe("when the tab is the last of its group", () => {
		it("deletes the group it left", () => {
			const strip = grouped(["a", "b"], { work: ["a"] });

			const regrouped = addToNewGroup(
				strip,
				{ tabId: "a", groupId: "play" },
				[],
			);

			expect(membersOf(regrouped)).toEqual({ play: ["a"] });
		});
	});
});

describe("addToGroup", () => {
	it("moves the tab to the end of the group's run", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		const regrouped = addToGroup(strip, { tabId: "a", groupId: "work" });

		expect(order(regrouped)).toEqual(["b", "c", "a", "d"]);
		expect(membersOf(regrouped)).toEqual({ work: ["b", "c", "a"] });
	});

	it("takes the tab out of the group it was in", () => {
		const strip = grouped(["a", "b", "c", "d"], {
			work: ["a", "b"],
			play: ["c", "d"],
		});

		const regrouped = addToGroup(strip, { tabId: "a", groupId: "play" });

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

		const renamed = renameGroup(strip, { groupId: "work", name: "Billing" });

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
