import { describe, expect, it } from "vitest";
import type { DiffLine } from "../command-replies.js";
import { pairLines } from "./line-pairs.js";

function line(
	origin: DiffLine["origin"],
	content: string,
	oldLineno: number | null,
	newLineno: number | null,
): DiffLine {
	return {
		origin,
		content,
		old_lineno: oldLineno,
		new_lineno: newLineno,
		spans: [],
		pairing: { kind: "unknown" },
	};
}

/** git's "\ No newline at end of file", as libgit2 hands it back: a line of the
 *  hunk, with the newline that closes the annotated line still attached. */
function noNewlineMarker(): DiffLine {
	return line("NoNewline", "\n\\ No newline at end of file\n", null, null);
}

/** The content each row seats on its old and new side, null where a side is
 *  empty. */
function seats(lines: DiffLine[]): [string | null, string | null][] {
	return pairLines(lines).map(({ left, right }) => [
		left?.line.content ?? null,
		right?.line.content ?? null,
	]);
}

describe("pairLines", () => {
	it("seats a context line on both sides", () => {
		expect(seats([line("Context", "hello", 1, 1)])).toEqual([
			["hello", "hello"],
		]);
	});

	it("seats a removed line beside the line added in its place", () => {
		const replacement = [
			line("Delete", "old", 1, null),
			line("Add", "new", null, 1),
		];

		expect(seats(replacement)).toEqual([["old", "new"]]);
	});

	it("leaves the new side empty where more lines were removed than added", () => {
		const lines = [
			line("Delete", "a", 1, null),
			line("Delete", "b", 2, null),
			line("Add", "c", null, 1),
		];

		expect(seats(lines)).toEqual([
			["a", "c"],
			["b", null],
		]);
	});

	it("leaves the old side empty where more lines were added than removed", () => {
		const lines = [
			line("Delete", "a", 1, null),
			line("Add", "b", null, 1),
			line("Add", "c", null, 2),
		];

		expect(seats(lines)).toEqual([
			["a", "b"],
			[null, "c"],
		]);
	});

	it("leaves the old side empty where lines were only added", () => {
		const lines = [line("Add", "a", null, 1), line("Add", "b", null, 2)];

		expect(seats(lines)).toEqual([
			[null, "a"],
			[null, "b"],
		]);
	});

	it("keeps each line's index in its hunk", () => {
		const lines = [
			line("Context", "x", 1, 1),
			line("Delete", "y", 2, null),
			line("Add", "z", null, 2),
		];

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
			{ ...line("Delete", "intro", 1, null), pairing: { kind: "alone" } },
			{
				...line("Delete", "sum(values)", 2, null),
				pairing: { kind: "partner", line: 2 },
			},
			{
				...line("Add", "sum(values) + 1", null, 1),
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
			{ ...line("Delete", "old prose", 1, null), pairing: { kind: "alone" } },
			{ ...line("Add", "new prose", null, 1), pairing: { kind: "alone" } },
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
				line("Delete", "last line", 4, null),
				noNewlineMarker(),
				line("Add", "last line\n", null, 4),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("last line");
			expect(rows[0].right?.line.content).toBe("last line\n");
		});

		it("keeps each side's lineIndex pointing at its own line", () => {
			const lines = [
				line("Delete", "last line", 4, null),
				noNewlineMarker(),
				line("Add", "last line\n", null, 4),
			];

			const rows = pairLines(lines);

			expect([rows[0].left?.lineIndex, rows[0].right?.lineIndex]).toEqual([
				0, 2,
			]);
		});

		it("gives the marker no row of its own", () => {
			const lines = [
				line("Context", "a\n", 1, 1),
				line("Delete", "last line", 2, null),
				noNewlineMarker(),
				line("Add", "last line\n", null, 2),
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
			const lines = [
				line("Delete", "old\n", 1, null),
				line("Add", "new", null, 1),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("old\n");
			expect(rows[0].right?.line.content).toBe("new");
		});

		it("occupies no row after a trailing context line", () => {
			const lines = [
				line("Delete", "x\n", 1, null),
				line("Add", "CHANGED\n", null, 1),
				line("Context", "last", 2, 2),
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
				line("Delete", "old last", 2, null),
				noNewlineMarker(),
				line("Add", "new last", null, 2),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("old last");
			expect(rows[0].right?.line.content).toBe("new last");
		});
	});
});
