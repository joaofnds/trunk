import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { gapAbove, gapsOf, prepend } from "./hunk-gaps.js";

const second = hunkWith("@@ -2 +2 @@", [removed("two", 2), added("TWO", 2)]);
const fifth = hunkWith("@@ -5 +5 @@", [removed("five", 5), added("FIVE", 5)]);
const file = changedFile([second, fifth]);

const whole = changedFile([
	hunkWith("@@ -1,6 +1,6 @@", [
		unchanged("one", 1),
		...second.lines,
		unchanged("three", 3),
		unchanged("four", 4),
		...fifth.lines,
		unchanged("six", 6),
	]),
]);

describe(gapAbove, () => {
	it("counts the lines from the top of the file to the first hunk", () => {
		expect(gapAbove(file, 0)).toBe(1);
	});

	it("counts the lines from the hunk above", () => {
		expect(gapAbove(file, 1)).toBe(2);
	});

	it("counts the line a hunk that only deletes comes after", () => {
		const deletion = changedFile([
			hunkWith("@@ -3 +2,0 @@", [removed("three", 3)]),
		]);

		expect(gapAbove(deletion, 0)).toBe(2);
	});
});

describe(gapsOf, () => {
	it("reads the unchanged lines above each hunk", () => {
		expect(gapsOf(file, { whole })).toEqual([
			[unchanged("one", 1)],
			[unchanged("three", 3), unchanged("four", 4)],
		]);
	});

	describe("when the whole file leaves out the middle of a gap", () => {
		it("reads the lines that run up to the hunk", () => {
			const edges = changedFile([
				hunkWith("@@ -1 +1 @@", [unchanged("one", 1)]),
				hunkWith("@@ -4,2 +4,2 @@", [unchanged("four", 4), ...fifth.lines]),
			]);

			expect(gapsOf(changedFile([fifth]), { whole: edges })).toEqual([
				[unchanged("four", 4)],
			]);
		});
	});

	describe("when the whole file is of another version", () => {
		it.each([
			{
				difference: "another path",
				other: { ...whole, path: "src/other.ts" },
			},
			{
				difference: "another id on the old side",
				other: { ...whole, old_id: anObjectId("other") },
			},
			{
				difference: "another id on the new side",
				other: { ...whole, new_id: anObjectId("other") },
			},
			{
				difference: "other text in a hunk",
				other: changedFile([
					hunkWith("@@ -1,5 +1,5 @@", [
						unchanged("one", 1),
						removed("two", 2),
						added("2", 2),
						unchanged("three", 3),
						unchanged("four", 4),
						...fifth.lines,
					]),
				]),
			},
			{
				difference: "a change between the hunks",
				other: changedFile([
					hunkWith("@@ -1,5 +1,6 @@", [
						unchanged("one", 1),
						...second.lines,
						added("new", 3),
						...fifth.lines,
					]),
				]),
			},
			{
				difference: "a change below the last hunk",
				other: changedFile([
					hunkWith("@@ -1,5 +1,6 @@", [
						...whole.hunks[0].lines,
						added("seven", 7),
					]),
				]),
			},
			{
				difference: "no line right above a hunk",
				other: changedFile([
					hunkWith("@@ -1,5 +1,5 @@", [
						unchanged("one", 1),
						...second.lines,
						unchanged("three", 3),
						...fifth.lines,
					]),
				]),
			},
		])("reads nothing for $difference", ({ other }) => {
			expect(gapsOf(file, { whole: other })).toBeNull();
		});
	});
});

describe(prepend, () => {
	const lines = [unchanged("three", 3), unchanged("four", 4)];

	it("starts the hunk at the first of the lines", () => {
		expect(prepend(fifth, lines)).toEqual(
			hunkWith("@@ -3,3 +3,3 @@", [...lines, ...fifth.lines]),
		);
	});

	it("keeps each line paired with the line it was paired with", () => {
		const [removal, addition] = fifth.lines;
		const paired = {
			...fifth,
			lines: [
				{ ...removal, pairing: { kind: "partner" as const, line: 1 } },
				{ ...addition, pairing: { kind: "partner" as const, line: 0 } },
			],
		};

		expect(prepend(paired, lines).lines.map(({ pairing }) => pairing)).toEqual([
			{ kind: "unknown" },
			{ kind: "unknown" },
			{ kind: "partner", line: 3 },
			{ kind: "partner", line: 2 },
		]);
	});

	describe("when there are no lines", () => {
		it("leaves the hunk as it was", () => {
			expect(prepend(fifth, [])).toBe(fifth);
		});
	});
});
