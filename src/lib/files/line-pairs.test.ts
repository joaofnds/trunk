import { describe, expect, it } from "vitest";
import {
	added,
	noNewlineMarker,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import type { DiffLine } from "../command-replies.js";
import { pairLines } from "./line-pairs.js";

/** The content each row seats on its old and new side, null where a side is
 *  empty. */
function seats(lines: readonly DiffLine[]): [string | null, string | null][] {
	return pairLines(lines).map(({ left, right }) => [
		left?.line.content ?? null,
		right?.line.content ?? null,
	]);
}

describe("pairLines", () => {
	it("seats a context line on both sides", () => {
		expect(seats([unchanged("hello", 1)])).toEqual([["hello", "hello"]]);
	});

	it("seats a removed line beside the line added in its place", () => {
		const replacement = [removed("old", 1), added("new", 1)];

		expect(seats(replacement)).toEqual([["old", "new"]]);
	});

	it("leaves the new side empty where more lines were removed than added", () => {
		const lines = [removed("a", 1), removed("b", 2), added("c", 1)];

		expect(seats(lines)).toEqual([
			["a", "c"],
			["b", null],
		]);
	});

	it("leaves the old side empty where more lines were added than removed", () => {
		const lines = [removed("a", 1), added("b", 1), added("c", 2)];

		expect(seats(lines)).toEqual([
			["a", "b"],
			[null, "c"],
		]);
	});

	it("leaves the old side empty where lines were only added", () => {
		const lines = [added("a", 1), added("b", 2)];

		expect(seats(lines)).toEqual([
			[null, "a"],
			[null, "b"],
		]);
	});

	it("keeps each line's index in its hunk", () => {
		const lines = [unchanged("x", 1), removed("y", 2), added("z", 2)];

		const rows = pairLines(lines);

		expect(
			rows.map(({ left, right }) => [left?.lineIndex, right?.lineIndex]),
		).toEqual([
			[0, 0],
			[1, 2],
		]);
	});

	it("seats each line beside the partner the word diff gave it", () => {
		const lines: DiffLine[] = [
			{ ...removed("intro", 1), pairing: { kind: "alone" } },
			{
				...removed("sum(values)", 2),
				pairing: { kind: "partner", line: 2 },
			},
			{
				...added("sum(values) + 1", 1),
				pairing: { kind: "partner", line: 1 },
			},
		];

		expect(seats(lines)).toEqual([
			["intro", null],
			["sum(values)", "sum(values) + 1"],
		]);
	});

	it("seats lines the word diff left alone in rows of their own", () => {
		const lines: DiffLine[] = [
			{ ...removed("old prose", 1), pairing: { kind: "alone" } },
			{ ...added("new prose", 1), pairing: { kind: "alone" } },
		];

		expect(seats(lines)).toEqual([
			["old prose", null],
			[null, "new prose"],
		]);
	});

	it("rejects an unknown line origin from the backend", () => {
		const lines = JSON.parse('[{"origin":"Addition","content":"new"}]');

		expect(() => pairLines(lines)).toThrow("Unknown diff origin Addition");
	});

	describe("when git's no-newline marker sits inside a run", () => {
		it("seats the replacement it splits in a single row", () => {
			const lines = [
				removed("last line", 4),
				noNewlineMarker(),
				added("last line\n", 4),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("last line");
			expect(rows[0].right?.line.content).toBe("last line\n");
		});

		it("keeps each side's lineIndex pointing at its own line", () => {
			const lines = [
				removed("last line", 4),
				noNewlineMarker(),
				added("last line\n", 4),
			];

			const rows = pairLines(lines);

			expect([rows[0].left?.lineIndex, rows[0].right?.lineIndex]).toEqual([
				0, 2,
			]);
		});

		it("gives the marker no row of its own", () => {
			const lines = [
				unchanged("a\n", 1),
				removed("last line", 2),
				noNewlineMarker(),
				added("last line\n", 2),
			];

			const rows = pairLines(lines);

			const rendered = rows.flatMap((row) =>
				[row.left?.line.content, row.right?.line.content].filter(
					(content) => content !== undefined,
				),
			);
			expect(rendered).not.toContain("\n\\ No newline at end of file\n");
		});
	});

	describe("when the marker closes a run", () => {
		it("occupies no row after a trailing add", () => {
			const lines = [removed("old\n", 1), added("new", 1), noNewlineMarker()];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("old\n");
			expect(rows[0].right?.line.content).toBe("new");
		});

		it("occupies no row after a trailing context line", () => {
			const lines = [
				removed("x\n", 1),
				added("CHANGED\n", 1),
				unchanged("last", 2),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(2);
			expect(rows[1].left?.line.content).toBe("last");
			expect(rows[1].right?.line.content).toBe("last");
		});
	});

	describe("when both sides lack the final newline", () => {
		it("seats the replacement in one row despite a marker on each side", () => {
			const lines = [
				removed("old last", 2),
				noNewlineMarker(),
				added("new last", 2),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("old last");
			expect(rows[0].right?.line.content).toBe("new last");
		});
	});
});
