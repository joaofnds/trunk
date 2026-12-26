import { describe, expect, it } from "vitest";
import {
	chip,
	closedChip,
	grouped,
	membersOf,
	order,
	stripOf,
	tab,
} from "../../__tests__/helpers/tabs/tab-strips.js";
import { stripItems } from "./tab-strip.js";
import { repair } from "./tab-strip-repair.js";

describe(repair, () => {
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
