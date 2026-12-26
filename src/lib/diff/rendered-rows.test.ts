import { describe, expect, it } from "vitest";
import {
	aChange,
	aHeading,
	anAddition,
	aParagraph,
	aRemoval,
	drawnText,
} from "../../__tests__/helpers/diff/markdown-rows.js";
import type { MarkdownRow } from "../command-replies.js";
import { absentSide, renderedRows } from "./rendered-rows.js";

function hunks(
	rows: readonly MarkdownRow[],
	{
		changedLines,
		contextLines,
	}: { changedLines: readonly number[]; contextLines: number },
) {
	const drawn = renderedRows(
		{ rows, changedLines, whitespaceOnly: false },
		{ contentMode: "hunk", contextLines },
	);

	return drawnText(drawn);
}

describe(renderedRows, () => {
	const page = [
		aChange("top", 1),
		...[2, 3, 4, 5, 6, 7].map((line) => aParagraph(`line ${line}`, line)),
		aChange("bottom", 8),
	];

	it("folds the lines further from a change than its context", () => {
		expect(hunks(page, { changedLines: [1, 8], contextLines: 2 })).toEqual([
			"top",
			"line 2",
			"line 3",
			"2 hidden",
			"line 6",
			"line 7",
			"bottom",
		]);
	});

	it("keeps only the changes when no context is asked for", () => {
		expect(hunks(page, { changedLines: [1, 8], contextLines: 0 })).toEqual([
			"top",
			"6 hidden",
			"bottom",
		]);
	});

	it("counts the blank lines between hidden blocks as hidden", () => {
		const rows = [aChange("top", 1), aParagraph("far", 10), aChange("end", 20)];

		expect(hunks(rows, { changedLines: [1, 20], contextLines: 3 })).toEqual([
			"top",
			"18 hidden",
			"end",
		]);
	});

	it("measures from the line that changed, not from the end of its long block", () => {
		const rows = [aChange("long", 1, 200), aParagraph("near the end", 201)];

		expect(hunks(rows, { changedLines: [1], contextLines: 3 })).toEqual([
			"long",
		]);
	});

	it("drops the lines before the first change and after the last without a fold", () => {
		const rows = [
			aParagraph("lead", 1),
			aChange("changed", 11),
			aParagraph("tail", 21),
		];

		expect(hunks(rows, { changedLines: [11], contextLines: 1 })).toEqual([
			"changed",
		]);
	});

	it("keeps the heading a change is under however far above it is", () => {
		const rows = [
			aHeading("Section", 1),
			aParagraph("prose", 3),
			aChange("changed", 20),
		];

		expect(hunks(rows, { changedLines: [20], contextLines: 3 })).toEqual([
			"Section",
			"18 hidden",
			"changed",
		]);
	});

	it("folds a heading whose own section holds no change", () => {
		const rows = [
			aChange("top", 1),
			aHeading("Untouched section", 10),
			aParagraph("prose", 12),
			aHeading("Changed section", 20),
			aChange("changed", 22),
		];

		expect(hunks(rows, { changedLines: [1, 22], contextLines: 3 })).toEqual([
			"top",
			"18 hidden",
			"Changed section",
			"changed",
		]);
	});

	it("gives a deleted block context on both sides of the place it left", () => {
		const rows = [
			aParagraph("far above", 5),
			aParagraph("above", 9),
			aRemoval("deleted", { first: 11, anchor: 9 }),
			aParagraph("below", 10),
			aParagraph("far below", 15),
		];

		expect(hunks(rows, { changedLines: [], contextLines: 1 })).toEqual([
			"above",
			"deleted",
			"below",
		]);
	});

	it("draws an unchanged document whole", () => {
		const rows = [aParagraph("one", 1), aParagraph("two", 30)];

		expect(hunks(rows, { changedLines: [], contextLines: 1 })).toEqual([
			"one",
			"two",
		]);
	});

	it("draws every row when the whole file is asked for", () => {
		const drawn = renderedRows(
			{ rows: page, changedLines: [1, 8], whitespaceOnly: false },
			{ contentMode: "full", contextLines: 0 },
		);

		expect(drawn).toHaveLength(page.length);
	});

	it("numbers the changes down the document", () => {
		const drawn = renderedRows(
			{ rows: page, changedLines: [1, 8], whitespaceOnly: false },
			{ contentMode: "hunk", contextLines: 0 },
		);

		expect(drawn).toEqual([
			{ kind: "row", row: page[0], change: 0 },
			{ kind: "hidden", lines: 6 },
			{ kind: "row", row: page[7], change: 1 },
		]);
	});
});

describe(absentSide, () => {
	it("is before when the file was added", () => {
		expect(absentSide([anAddition("new", 1)])).toBe("before");
	});

	it("is after when the file was deleted", () => {
		expect(absentSide([aRemoval("old", { first: 1, anchor: 0 })])).toBe(
			"after",
		);
	});

	it("is neither when both sides hold a block", () => {
		const rows = [anAddition("new", 1), aParagraph("kept", 3)];

		expect(absentSide(rows)).toBeNull();
	});

	it("is neither when the file is empty", () => {
		expect(absentSide([])).toBeNull();
	});
});
