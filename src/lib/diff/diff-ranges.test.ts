import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	rowOptions,
	rowsOf,
	shapesOf,
	threadOn,
} from "../../__tests__/helpers/diff-row-fixture.js";
import type { Thread } from "../command-replies.js";
import { buildInlineRows, buildSplitRows } from "./build-diff-rows.js";
import { attachRanges, rangeEdgeAt } from "./diff-ranges.js";
import type { DiffRowModel } from "./diff-rows.js";

const fourAdded = changedFile([
	hunkWith("@@ -0,0 +1,4 @@", [
		added("one", 1),
		added("two", 2),
		added("three", 3),
		added("four", 4),
	]),
]);

function inlineRanges(comments: readonly Thread[]): DiffRowModel {
	return attachRanges(buildInlineRows([fourAdded], rowOptions({ comments })));
}

/** The rows an edge is drawn on while `activeThread` is the active one. */
function edgeRows(model: DiffRowModel, activeThread: string | null): number[] {
	return Array.from(model.rows.keys()).filter((index) =>
		rangeEdgeAt(model, index, activeThread),
	);
}

describe("attachRanges", () => {
	it("draws an edge from a thread's first line down to its comment", () => {
		const model = inlineRanges([threadOn("range", "New", 2, 3)]);

		expect(edgeRows(model, null)).toEqual([1, 2]);
		expect(rangeEdgeAt(model, 1, null)).toEqual({
			threadId: "range",
			side: "New",
			start: true,
		});
		expect(rangeEdgeAt(model, 2, null)).toEqual({
			threadId: "range",
			side: "New",
			start: false,
		});
	});

	it("hands the comment the range it ends", () => {
		const range = threadOn("range", "New", 2, 3);

		const [comment] = rowsOf(inlineRanges([range]), "comment");

		expect(comment.attachedRanges).toEqual(
			new Map([
				[
					"range",
					{
						thread: range,
						side: "New",
						startRow: 1,
						commentRow: 3,
						overlaps: false,
					},
				],
			]),
		);
	});

	it("attaches a range on the old side", () => {
		const twoRemoved = changedFile([
			hunkWith("@@ -1,2 +0,0 @@", [
				removed("old one", 1),
				removed("old two", 2),
			]),
		]);
		const comments = [threadOn("range", "Old", 1, 2)];

		const model = attachRanges(
			buildInlineRows([twoRemoved], rowOptions({ comments })),
		);

		expect(rangeEdgeAt(model, 0, null)).toEqual({
			threadId: "range",
			side: "Old",
			start: true,
		});
	});

	it("draws the edge in place of the marker on the range's first line", () => {
		const model = inlineRanges([threadOn("range", "New", 1, 2)]);

		expect(rowsOf(model, "line")[0].marker).toBeNull();
	});

	it("keeps the marker for a one-line thread that starts on the same line", () => {
		const model = inlineRanges([
			threadOn("range", "New", 1, 2),
			{ ...threadOn("single", "New", 1), state: "done" },
		]);

		expect(rowsOf(model, "line")[0].marker).toMatchObject({
			count: 1,
			tone: "done",
		});
	});

	it("leaves another thread's comment inside the range without an edge", () => {
		const threeUnchanged = changedFile([
			hunkWith("@@ -1,3 +1,3 @@", [
				unchanged("one", 1),
				unchanged("two", 2),
				unchanged("three", 3),
			]),
		]);
		const comments = [
			threadOn("range", "New", 1, 3),
			threadOn("other", "Old", 2),
		];

		const model = attachRanges(
			buildSplitRows([threeUnchanged], rowOptions({ comments })),
		);

		expect(shapesOf(model)).toEqual([
			"pair",
			"pair",
			["other"],
			"pair",
			["range"],
		]);
		expect(edgeRows(model, null)).toEqual([0, 1, 3]);
	});

	it("draws the edge on a removed line inside a range on the new side", () => {
		const replaced = changedFile([
			hunkWith("@@ -1,2 +1,2 @@", [
				unchanged("one", 1),
				removed("two", 2),
				added("deux", 2),
			]),
		]);
		const comments = [threadOn("range", "New", 1, 2)];

		const model = attachRanges(
			buildInlineRows([replaced], rowOptions({ comments })),
		);

		expect(edgeRows(model, null)).toEqual([0, 1, 2]);
	});

	it.each([
		{
			name: "a stale thread",
			thread: { ...threadOn("t1", "New", 1, 2), stale: true },
		},
		{ name: "a thread on one line", thread: threadOn("t1", "New", 2) },
	])("draws no edge for $name", ({ thread }) => {
		const model = inlineRanges([thread]);

		expect(model.rangeAttachments.size).toBe(0);
		expect(edgeRows(model, null)).toEqual([]);
	});

	it("draws no edge when the hunks leave out part of the range", () => {
		const apart = changedFile([
			hunkWith("@@ -0,0 +1 @@", [added("one", 1)]),
			hunkWith("@@ -7,0 +9 @@", [added("nine", 9)]),
		]);
		const comments = [threadOn("spans the gap", "New", 1, 9)];

		const model = attachRanges(
			buildInlineRows([apart], rowOptions({ content: "hunk", comments })),
		);

		expect(shapesOf(model)).toEqual([
			"hunk-header",
			"line",
			"hunk-header",
			"line",
			["spans the gap"],
		]);
		expect(model.rangeAttachments.size).toBe(0);
	});
});

describe.each([
	{ name: "inline", build: buildInlineRows, code: "line" },
	{ name: "side by side", build: buildSplitRows, code: "pair" },
])("two ranges that overlap, $name", ({ build, code }) => {
	const comments = [
		threadOn("first", "New", 1, 3),
		threadOn("second", "New", 2, 4),
	];
	const model = attachRanges(build([fourAdded], rowOptions({ comments })));

	it("keep their comments at their last lines", () => {
		expect(shapesOf(model)).toEqual([
			code,
			code,
			code,
			["first"],
			code,
			["second"],
		]);
	});

	it("draw no edge while neither is active", () => {
		expect(edgeRows(model, null)).toEqual([]);
	});

	it.each([
		{ active: "first", expected: [0, 1, 2] },
		{ active: "second", expected: [1, 2, 4] },
	])("trace the $active while it is the active one", ({ active, expected }) => {
		expect(edgeRows(model, active)).toEqual(expected);
	});
});

describe("ranges on both sides of the same pairs", () => {
	const comments = [
		threadOn("old", "Old", 1, 2),
		threadOn("new", "New", 1, 2),
		threadOn("tail", "New", 2, 3),
	];
	const model = attachRanges(
		buildSplitRows(
			[
				changedFile([
					hunkWith("@@ -1,3 +1,3 @@", [
						removed("old one", 1),
						removed("old two", 2),
						removed("old three", 3),
						added("new one", 1),
						added("new two", 2),
						added("new three", 3),
					]),
				]),
			],
			rowOptions({ comments }),
		),
	);

	it("hang from the one comment row they end on", () => {
		const [sameEnd] = rowsOf(model, "comment");

		expect(Array.from(sameEnd.attachedRanges?.keys() ?? [])).toEqual([
			"new",
			"old",
		]);
	});

	it("all overlap, the one that starts inside them included", () => {
		expect(
			Array.from(model.rangeAttachments.values()).map((range) => [
				range.thread.id,
				range.overlaps,
			]),
		).toEqual([
			["new", true],
			["old", true],
			["tail", true],
		]);
	});

	it.each([
		{ active: "old", side: "Old" },
		{ active: "new", side: "New" },
	])("trace the $side side for the $active thread", ({ active, side }) => {
		expect(rangeEdgeAt(model, 0, active)).toEqual({
			threadId: active,
			side,
			start: true,
		});
	});
});
