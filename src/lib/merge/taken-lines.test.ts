import { describe, expect, it } from "vitest";
import {
	conflictRegion as conflict,
	mergedRegion as merged,
} from "../../__tests__/helpers/factories.js";
import {
	oursLine as ours,
	theirsLine as theirs,
} from "../../__tests__/helpers/merge/source-lines.js";
import { getConflictIndices, TakenLines } from "./taken-lines.js";

describe(TakenLines, () => {
	describe("taking all of a side", () => {
		const regions = [
			merged("A"),
			conflict(["X1", "X2"], ["Y1"]),
			merged("C"),
			conflict(["Z1"], ["W1", "W2"]),
		];

		it.each([
			{ side: "ours", lines: [ours(1, 0), ours(1, 1), ours(3, 0)] },
			{ side: "theirs", lines: [theirs(1, 0), theirs(3, 0), theirs(3, 1)] },
		] as const)(
			"holds every line $side has in a conflict",
			({ side, lines }) => {
				expect(TakenLines.allOf(side, regions)).toEqual(TakenLines.of(lines));
			},
		);
	});

	describe("pressing a side's heading", () => {
		const regions = [conflict(["X1", "X2"], ["Y1"]), merged("C")];

		it("takes the lines of that side still missing", () => {
			const taken = TakenLines.of([ours(0, 1)]);

			expect(taken.toggleSide("ours", 0, regions)).toEqual(
				TakenLines.of([ours(0, 1), ours(0, 0)]),
			);
		});

		it("puts the side back once all of it is taken", () => {
			const taken = TakenLines.of([ours(0, 0), ours(0, 1), theirs(0, 0)]);

			expect(taken.toggleSide("ours", 0, regions)).toEqual(
				TakenLines.of([theirs(0, 0)]),
			);
		});
	});

	it("takes both sides of a conflict and keeps what the others gave", () => {
		const regions = [
			conflict(["X"], ["Y"]),
			merged("A"),
			conflict(["Z"], ["W"]),
		];

		const taken = TakenLines.of([theirs(0, 0)]).takeBoth(2, regions);

		expect(taken).toEqual(
			TakenLines.of([theirs(0, 0), ours(2, 0), theirs(2, 0)]),
		);
	});

	describe("pressing a line", () => {
		it("takes it, and puts it back on the next press", () => {
			const pressed = ours(1, 2);

			const taken = TakenLines.NONE.toggleLine(pressed, pressed);

			expect(taken).toEqual(TakenLines.of([pressed]));
			expect(taken.toggleLine(pressed, pressed)).toEqual(TakenLines.NONE);
		});

		it("takes the lines between it and the one it runs from", () => {
			const taken = TakenLines.of([ours(1, 3)]).toggleLine(
				ours(1, 1),
				ours(1, 3),
			);

			expect(taken).toEqual(
				TakenLines.of([ours(1, 3), ours(1, 1), ours(1, 2)]),
			);
		});

		it("puts the run back when it was taken", () => {
			const all = TakenLines.of([ours(1, 1), ours(1, 2), ours(1, 3)]);

			expect(all.toggleLine(ours(1, 3), ours(1, 2))).toEqual(
				TakenLines.of([ours(1, 1)]),
			);
		});

		it.each([
			{ place: "the other side", from: theirs(1, 3) },
			{ place: "another conflict", from: ours(3, 3) },
		])("takes one line when the run would start on $place", ({ from }) => {
			expect(TakenLines.NONE.toggleLine(ours(1, 1), from)).toEqual(
				TakenLines.of([ours(1, 1)]),
			);
		});
	});

	describe("a side's progress", () => {
		it("counts the lines of that side that are taken", () => {
			const regions = [conflict(["X1", "X2", "X3"], ["Y1"])];
			const taken = TakenLines.of([ours(0, 1), theirs(0, 0)]);

			expect(taken.progress("ours", 0, regions)).toEqual({
				taken: 1,
				total: 3,
			});
		});

		it("counts a side that deleted the lines as one choice", () => {
			const regions = [conflict([], ["Y1"])];
			const taken = TakenLines.NONE.toggleSide("ours", 0, regions);

			expect(taken.progress("ours", 0, regions)).toEqual({
				taken: 1,
				total: 1,
			});
		});
	});

	describe("resolving a conflict", () => {
		const regions = [conflict([], ["Y"]), conflict(["Z"], ["W"])];

		it.each([
			{ choice: "a line", taken: TakenLines.of([theirs(0, 0)]) },
			{ choice: "a deletion", taken: TakenLines.allOf("ours", [regions[0]]) },
		])("takes $choice", ({ taken }) => {
			expect(taken.resolves(0, regions)).toBe(true);
			expect(taken.resolves(1, regions)).toBe(false);
		});
	});
});

describe(getConflictIndices, () => {
	it("returns indices of conflict regions only", () => {
		const regions = [
			merged("A"),
			conflict(["X"], ["Y"]),
			merged("C"),
			conflict(["Z"], ["W"]),
			merged("E"),
		];

		expect(getConflictIndices(regions)).toEqual([1, 3]);
	});
});
