import { describe, expect, it } from "vitest";
import {
	chip,
	closedChip,
	folded,
	grouped,
	tab,
} from "../../__tests__/helpers/tab-strips.js";
import { closeGroup } from "./closed-groups.js";
import { dropGroup, dropTab } from "./tab-drops.js";
import { addToGroup, removeTab } from "./tab-groups.js";
import { canMoveTab, moveTab } from "./tab-moves.js";
import { stripItems } from "./tab-strip.js";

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

describe("beside a closed chip", () => {
	/** a, [work], c, d */
	const strip = closeGroup(
		grouped(["a", "b", "c", "d"], { work: ["b"] }),
		"work",
	);

	it("lands a tab dropped just before the chip before it", () => {
		const dropped = dropTab(strip, "d", {
			previous: tab("a"),
			next: closedChip("work"),
			trailing: "outside",
		});

		expect(stripItems(dropped)).toEqual([
			tab("a"),
			tab("d"),
			closedChip("work"),
			tab("c"),
		]);
	});

	it("lands a tab dropped just after the chip after it", () => {
		const dropped = dropTab(strip, "d", {
			previous: closedChip("work"),
			next: tab("c"),
			trailing: "outside",
		});

		expect(stripItems(dropped)).toEqual([
			tab("a"),
			closedChip("work"),
			tab("d"),
			tab("c"),
		]);
	});

	it("keeps the chip in place when the tab before it is dragged away", () => {
		const dropped = dropTab(strip, "a", {
			previous: tab("c"),
			next: tab("d"),
			trailing: "outside",
		});

		expect(stripItems(dropped)).toEqual([
			closedChip("work"),
			tab("c"),
			tab("a"),
			tab("d"),
		]);
	});

	it.each([
		{
			side: "before",
			previous: tab("a"),
			next: closedChip("work"),
			after: [tab("a"), chip("play"), tab("d"), closedChip("work"), tab("c")],
		},
		{
			side: "after",
			previous: closedChip("work"),
			next: tab("c"),
			after: [tab("a"), closedChip("work"), chip("play"), tab("d"), tab("c")],
		},
	])(
		"lands a group dropped just $side the chip on that side",
		({ previous, next, after }) => {
			const twoGroups = closeGroup(
				grouped(["a", "b", "c", "d"], { work: ["b"], play: ["d"] }),
				"work",
			);

			const dropped = dropGroup(twoGroups, "play", { previous, next });

			expect(stripItems(dropped)).toEqual(after);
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

		expect(
			stripItems(addToGroup(behind, { tabId: "d", groupId: "play" })),
		).toEqual([tab("a"), chip("play"), tab("b"), tab("d"), closedChip("work")]);
	});
});
