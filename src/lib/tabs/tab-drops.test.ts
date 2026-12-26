import { describe, expect, it } from "vitest";
import {
	chip,
	folded,
	grouped,
	membersOf,
	order,
	stripOf,
	tab,
} from "../../__tests__/helpers/tabs/tab-strips.js";
import { dropGroup, dropTab } from "./tab-drops.js";

describe(dropTab, () => {
	it("moves an ungrouped tab between ungrouped tabs", () => {
		const strip = stripOf("a", "b", "c");

		expect(
			order(
				dropTab(strip, "a", {
					previous: tab("b"),
					next: tab("c"),
					trailing: "outside",
				}),
			),
		).toEqual(["b", "a", "c"]);
	});

	it("moves a tab to the front of the strip", () => {
		const strip = grouped(["a", "b", "c"], { work: ["a", "b"] });

		const dropped = dropTab(strip, "c", {
			previous: null,
			next: chip("work"),
			trailing: "outside",
		});

		expect(order(dropped)).toEqual(["c", "a", "b"]);
		expect(membersOf(dropped)).toEqual({ work: ["a", "b"] });
	});

	it("puts a tab dropped inside a group's run into the group", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const dropped = dropTab(strip, "a", {
			previous: tab("b"),
			next: tab("c"),
			trailing: "outside",
		});

		expect(order(dropped)).toEqual(["b", "a", "c"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "a", "c"] });
	});

	it("puts a tab dropped just after an open group's chip at its head", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		const dropped = dropTab(strip, "a", {
			previous: chip("work"),
			next: tab("b"),
			trailing: "outside",
		});

		expect(order(dropped)).toEqual(["a", "b", "c"]);
		expect(membersOf(dropped)).toEqual({ work: ["a", "b", "c"] });
	});

	it("places a tab dropped after a folded chip past the whole group", () => {
		const strip = folded(
			grouped(["a", "b", "c"], { work: ["b", "c"] }),
			"work",
		);

		const dropped = dropTab(strip, "a", {
			previous: chip("work"),
			next: null,
			trailing: "outside",
		});

		expect(order(dropped)).toEqual(["b", "c", "a"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "c"] });
	});

	it("keeps a member dropped at the end of its own run in the group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b", "c"] });

		const dropped = dropTab(strip, "a", {
			previous: tab("c"),
			next: tab("d"),
			trailing: "join-group",
		});

		expect(order(dropped)).toEqual(["b", "c", "a", "d"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "c", "a"] });
	});

	it("takes a member dropped past its run out of the group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b", "c"] });

		const dropped = dropTab(strip, "a", {
			previous: tab("d"),
			next: null,
			trailing: "outside",
		});

		expect(order(dropped)).toEqual(["b", "c", "d", "a"]);
		expect(membersOf(dropped)).toEqual({ work: ["b", "c"] });
	});

	it("leaves a group's lone tab dropped back behind its chip where it was", () => {
		const strip = grouped(["a", "b"], { work: ["b"] });

		expect(
			dropTab(strip, "b", {
				previous: chip("work"),
				next: null,
				trailing: "outside",
			}),
		).toEqual(strip);
	});

	it("deletes the group whose last tab is dragged out", () => {
		const strip = grouped(["a", "b"], { work: ["a"] });

		expect(
			dropTab(strip, "a", {
				previous: tab("b"),
				next: null,
				trailing: "outside",
			}).groups,
		).toEqual([]);
	});
});

describe(dropGroup, () => {
	it("moves the whole group after the tab it was dropped behind", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["a", "b"] });

		const dropped = dropGroup(strip, "work", {
			previous: tab("d"),
			next: null,
		});

		expect(order(dropped)).toEqual(["c", "d", "a", "b"]);
		expect(membersOf(dropped)).toEqual({ work: ["a", "b"] });
	});

	it("moves the whole group to the front", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(
			order(dropGroup(strip, "work", { previous: null, next: tab("a") })),
		).toEqual(["b", "c", "a"]);
	});

	it("moves a group dropped inside another group's run past that run", () => {
		const strip = grouped(["a", "b", "c", "d"], {
			work: ["a"],
			play: ["b", "c", "d"],
		});

		const dropped = dropGroup(strip, "work", {
			previous: tab("b"),
			next: tab("c"),
		});

		expect(order(dropped)).toEqual(["b", "c", "d", "a"]);
	});

	it("leaves a group in place when its chip is dropped among its own tabs", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		expect(
			dropGroup(strip, "work", { previous: tab("b"), next: tab("c") }),
		).toEqual(strip);
	});

	it("moves a group dropped after a folded chip past that group", () => {
		const strip = folded(
			grouped(["a", "b", "c"], { work: ["a"], play: ["b", "c"] }),
			"play",
		);

		expect(
			order(dropGroup(strip, "work", { previous: chip("play"), next: null })),
		).toEqual(["b", "c", "a"]);
	});
});
