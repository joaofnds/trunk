import { describe, expect, it } from "vitest";
import {
	closedChip,
	grouped,
	membersOf,
	order,
	tab,
} from "../../__tests__/helpers/tab-strips.js";
import {
	closeFailed,
	closeGroup,
	closeTabs,
	forgetGroup,
	reopenGroup,
} from "./closed-groups.js";
import { stripItems } from "./tab-strip.js";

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
