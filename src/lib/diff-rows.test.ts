import { describe, expect, it } from "vitest";
import { aPinnedThread, aThread } from "../__tests__/helpers/thread-fixture.js";
import type {
	DiffHunk,
	DiffLine,
	DiffOrigin,
	FileDiff,
	Side,
	Thread,
} from "./command-replies.js";
import {
	attachRanges,
	type BuildOptions,
	buildInlineRows,
	buildSplitRows,
	changeRunEnd,
	diffHoldsComposer,
	FIXED_ROW_HEIGHTS,
	rangeEdgeAt,
	readingLineAt,
	rowHeights,
	rowIndexForLine,
	rowIndexForReadingLine,
	stepRows,
} from "./diff-rows.js";
import { displayColumns } from "./display-columns.js";
import { ALL_THREADS } from "./review-filter.js";

function line(
	origin: DiffOrigin,
	content: string,
	oldNo: number | null,
	newNo: number | null,
): DiffLine {
	return {
		origin,
		content,
		old_lineno: oldNo,
		new_lineno: newNo,
		spans: [],
		pairing: { kind: "unknown" },
	};
}

function hunk(header: string, lines: DiffLine[]): DiffHunk {
	return {
		header,
		old_start: 1,
		old_lines: lines.length,
		new_start: 1,
		new_lines: lines.length,
		lines,
	};
}

function file(path: string, hunks: DiffHunk[], isBinary = false): FileDiff {
	return {
		path,
		old_path: null,
		status: "Modified",
		is_binary: isBinary,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks,
	};
}

function thread(
	id: string,
	side: Side,
	startLine: number,
	endLine: number,
): Thread {
	return aThread({
		id,
		review_id: "review-1",
		text: id,
		anchor: {
			commit_oid: "oid",
			file_path: "src/main.ts",
			source: "FullFile",
			side,
			start_line: startLine,
			end_line: endLine,
		},
	});
}

const fullMode: BuildOptions = {
	reviewFilter: ALL_THREADS,
	content: "full",
	comments: [],
	collapsed: new Set(),
	fileHeaders: false,
	tabSize: 4,
	invisibles: false,
};

it.each([buildInlineRows, buildSplitRows])(
	"keeps both overlapping cards at their end lines and traces either range",
	(build) => {
		const diff = file("src/main.ts", [
			hunk("@@", [
				line("Add", "one", null, 1),
				line("Add", "two", null, 2),
				line("Add", "three", null, 3),
				line("Add", "four", null, 4),
			]),
		]);
		const options = {
			...fullMode,
			comments: [thread("first", "New", 1, 3), thread("second", "New", 2, 4)],
		};

		const model = attachRanges(build([diff], options));
		const { rows } = model;
		const content = build === buildInlineRows ? "line" : "pair";

		expect(rows.map((row) => row.kind)).toEqual([
			content,
			content,
			content,
			"comment",
			content,
			"comment",
		]);
		expect(rows[3]).toMatchObject({ threads: [{ id: "first" }] });
		expect(rows[5]).toMatchObject({ threads: [{ id: "second" }] });
		expect(model.rangeAttachments?.get("second")).toMatchObject({
			startRow: 1,
			commentRow: 5,
			overlaps: true,
		});
		expect(
			rows.map((_, index) => rangeEdgeAt(model, index, null)).filter(Boolean),
		).toEqual([]);
		const traced = (id: string) =>
			rows.flatMap((_, index) =>
				rangeEdgeAt(model, index, id) ? [index] : [],
			);
		expect(traced("first")).toEqual([0, 1, 2]);
		expect(traced("second")).toEqual([1, 2, 4]);

		expect(
			rows.flatMap((row) => {
				if (row.kind === "line") return [row.line.content];
				if (row.kind === "pair" && row.row.right)
					return [row.row.right.line.content];
				return [];
			}),
		).toEqual(["one", "two", "three", "four"]);
		expect(stepRows(model, "full")).toEqual([0]);
		expect(rowIndexForLine(model, diff.path, 0, 3)).toBe(4);
	},
);

it("attaches separate threads ending at one paired row on both sides", () => {
	const diff = file("src/main.ts", [
		hunk("@@", [
			line("Delete", "old one", 1, null),
			line("Delete", "old two", 2, null),
			line("Delete", "old three", 3, null),
			line("Add", "new one", null, 1),
			line("Add", "new two", null, 2),
			line("Add", "new three", null, 3),
		]),
	]);
	const base = buildSplitRows([diff], {
		...fullMode,
		comments: [
			thread("old", "Old", 1, 2),
			thread("new", "New", 1, 2),
			thread("tail", "New", 2, 3),
		],
	});

	const model = attachRanges(base);
	const { rows, rangeAttachments } = model;

	const sameEnd = rows[2];
	expect(sameEnd.kind).toBe("comment");
	if (sameEnd.kind !== "comment") return;
	expect([...(sameEnd.attachedRanges?.keys() ?? [])].sort()).toEqual([
		"new",
		"old",
	]);
	expect(rangeAttachments?.get("old")).toMatchObject({
		side: "Old",
		overlaps: true,
	});
	expect(rangeAttachments?.get("new")).toMatchObject({
		side: "New",
		overlaps: true,
	});
	expect(rangeAttachments?.get("tail")).toMatchObject({
		side: "New",
		overlaps: true,
	});
	expect(rangeEdgeAt(model, 0, "old")).toEqual({
		threadId: "old",
		side: "Old",
		start: true,
	});
	expect(rangeEdgeAt(model, 0, "new")).toEqual({
		threadId: "new",
		side: "New",
		start: true,
	});
});

it("attaches a before-side range to its comment", () => {
	const diff = file("src/main.ts", [
		hunk("@@", [
			line("Delete", "old one", 1, null),
			line("Delete", "old two", 2, null),
		]),
	]);
	const comment = thread("folded", "Old", 1, 2);
	const base = buildInlineRows([diff], { ...fullMode, comments: [comment] });

	const { rows } = attachRanges(base);

	expect(rows.map((row) => row.kind)).toEqual(["line", "line", "comment"]);
	expect(rows[2]).toMatchObject({
		attachedRanges: new Map([
			["folded", expect.objectContaining({ thread: comment })],
		]),
	});
});

it("keeps the gutter marker for a single-line thread sharing a range start", () => {
	const diff = file("src/main.ts", [
		hunk("@@", [line("Add", "one", null, 1), line("Add", "two", null, 2)]),
	]);
	const base = buildInlineRows([diff], {
		...fullMode,
		comments: [
			thread("range", "New", 1, 2),
			{ ...thread("single", "New", 1, 1), state: "done" },
		],
	});

	expect(attachRanges(base).rows[0]).toMatchObject({
		kind: "line",
		marker: { count: 1, tone: "done" },
	});
});

it("leaves an unrelated comment card outside the range edge", () => {
	const diff = file("src/main.ts", [
		hunk("@@", [
			line("Context", "one", 1, 1),
			line("Context", "two", 2, 2),
			line("Context", "three", 3, 3),
		]),
	]);
	const base = buildSplitRows([diff], {
		...fullMode,
		comments: [thread("range", "New", 1, 3), thread("other", "Old", 2, 2)],
	});

	const { rows, rangeEdges } = attachRanges(base);
	const unrelated = rows.findIndex(
		(row) => row.kind === "comment" && row.threads[0]?.id === "other",
	);

	expect(unrelated).toBeGreaterThan(0);
	expect(rangeEdges?.has(unrelated)).toBe(false);
	expect(rangeEdges?.get(unrelated + 1)).toMatchObject({ threadId: "range" });
});

it("draws the same edge on a deleted line inside a new-side range as on its other lines", () => {
	const diff = file("src/main.ts", [
		hunk("@@", [
			line("Context", "one", 1, 1),
			line("Delete", "two", 2, null),
			line("Add", "deux", null, 2),
		]),
	]);
	const base = buildInlineRows([diff], {
		...fullMode,
		comments: [thread("range", "New", 1, 2)],
	});

	const model = attachRanges(base);
	const deleted = model.rows.findIndex(
		(row) => row.kind === "line" && row.line.content === "two",
	);

	expect(rangeEdgeAt(model, deleted, null)).toEqual({
		threadId: "range",
		side: "New",
		start: false,
	});
});

it("keeps the existing card when part of its range is outside the visible hunks", () => {
	const diff = file("src/main.ts", [
		hunk("@@ -1 +1 @@", [line("Add", "one", null, 1)]),
		hunk("@@ -9 +9 @@", [line("Add", "nine", null, 9)]),
	]);
	const base = buildInlineRows([diff], {
		...fullMode,
		content: "hunk",
		comments: [thread("spans-gap", "New", 1, 9)],
	});

	const { rows, rangeEdges } = attachRanges(base);

	expect(rows.map((row) => row.kind)).toEqual([
		"hunk-header",
		"line",
		"hunk-header",
		"line",
		"comment",
	]);
	expect(rangeEdges).toBeUndefined();
});

const twoHunks = file("src/main.ts", [
	hunk("@@ -1,2 +1,2 @@", [
		line("Context", "first", 1, 1),
		line("Add", "second", null, 2),
	]),
	hunk("@@ -9,1 +9,1 @@", [line("Context", "third", 9, 9)]),
]);

describe.each([
	{ name: "buildInlineRows", build: buildInlineRows },
	{ name: "buildSplitRows", build: buildSplitRows },
])("$name", ({ build }) => {
	it("keeps line and gap comments with their file when line numbers repeat", () => {
		const other = file("src/other.ts", twoHunks.hunks);
		const visible = thread("visible", "New", 2, 2);
		const between = thread("between", "Old", 4, 4);

		const { rows } = build([other, twoHunks], {
			...fullMode,
			content: "hunk",
			fileHeaders: true,
			comments: [visible, between],
		});

		expect(rows.filter((row) => row.kind === "comment")).toMatchObject([
			{ path: twoHunks.path, threads: [visible] },
			{ path: twoHunks.path, threads: [between] },
		]);
	});
});

describe("buildInlineRows", () => {
	it("flattens every hunk's lines into one row per line in full mode", () => {
		const model = buildInlineRows([twoHunks], fullMode);

		expect(model.rows.map((row) => row.kind)).toEqual(["line", "line", "line"]);
	});

	it("carries the hunk index, the in-hunk line index and the flat index", () => {
		const model = buildInlineRows([twoHunks], fullMode);

		const indices = model.rows.map((row) =>
			row.kind === "line"
				? [row.hunkIndex, row.lineIndex, row.flatIndex]
				: null,
		);

		expect(indices).toEqual([
			[0, 0, 0],
			[0, 1, 1],
			[1, 0, 2],
		]);
	});

	it("precedes each hunk's lines with a header row in hunk mode", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		expect(model.rows.map((row) => row.kind)).toEqual([
			"hunk-header",
			"line",
			"line",
			"hunk-header",
			"line",
		]);
	});

	it("emits a comment row directly after the line its thread anchors to", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [thread("t1", "New", 2, 2)],
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"line",
			"line",
			"comment",
			"line",
		]);
	});

	it("holds every thread anchored to the same line in one comment row", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [thread("t1", "New", 2, 2), thread("t2", "New", 2, 2)],
		});

		const comment = model.rows.find((row) => row.kind === "comment");

		expect(
			comment?.kind === "comment" && comment.threads.map((t) => t.id),
		).toEqual(["t1", "t2"]);
	});

	it("anchors the comment row to its line's indices", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [thread("t1", "New", 2, 2)],
		});

		const comment = model.rows.find((row) => row.kind === "comment");

		expect(
			comment?.kind === "comment" && [
				comment.hunkIndex,
				comment.lineIndex,
				comment.flatIndex,
			],
		).toEqual([0, 1, 1]);
	});

	it("removes a comment row when its threads do not match the selected filter", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			reviewFilter: { states: ["open"], stale: true },
			comments: [{ ...thread("t1", "New", 2, 2), state: "done" }],
		});

		expect(model.rows.some((row) => row.kind === "comment")).toBe(false);
	});

	it("omits comment rows while every thread is hidden", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			reviewFilter: "none",
			comments: [thread("t1", "New", 2, 2)],
		});

		expect(model.rows.some((row) => row.kind === "comment")).toBe(false);
	});

	it("marks where threads start with their count and most urgent state", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [
				thread("t1", "New", 1, 2),
				{ ...thread("t2", "New", 2, 2), state: "done" },
				{ ...thread("t3", "New", 2, 2), state: "dismissed" },
			],
		});

		const markers = model.rows
			.filter((row) => row.kind === "line")
			.map((row) => row.marker);

		expect(markers).toMatchObject([
			{ count: 1, tone: "open" },
			{ count: 2, tone: "done" },
			null,
		]);
	});

	it("marks only the threads the selected filter shows", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			reviewFilter: { states: ["open"], stale: true },
			comments: [
				thread("t1", "New", 2, 2),
				{ ...thread("t2", "New", 2, 2), state: "done" },
			],
		});

		const markers = model.rows
			.filter((row) => row.kind === "line")
			.map((row) => row.marker);

		expect(markers).toMatchObject([null, { count: 1, tone: "open" }, null]);
	});

	it("writes a binary file's row with its size on each side", () => {
		const binary = {
			...file("assets/logo.png", [], true),
			old_size: 6,
			new_size: 8,
			old_id: null,
			new_id: null,
		};

		const model = buildInlineRows([binary], { ...fullMode, fileHeaders: true });

		expect(model.rows[1]).toEqual({
			kind: "binary",
			path: "assets/logo.png",
			text: "Binary file, 6 bytes → 8 bytes",
		});
	});

	it("emits a header row and a binary row, and no line rows, for a binary file", () => {
		const binary = file("assets/logo.png", [], true);

		const model = buildInlineRows([binary], { ...fullMode, fileHeaders: true });

		expect(model.rows.map((row) => row.kind)).toEqual([
			"file-header",
			"binary",
		]);
	});

	it("emits only the header row for a collapsed file", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			fileHeaders: true,
			collapsed: new Set(["src/main.ts"]),
		});

		expect(model.rows.map((row) => row.kind)).toEqual(["file-header"]);
	});

	it("marks the header row of a collapsed file collapsed", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			fileHeaders: true,
			collapsed: new Set(["src/main.ts"]),
		});

		const header = model.rows[0];

		expect(header.kind === "file-header" && header.collapsed).toBe(true);
	});

	it("omits the header row for a view that shows no file header", () => {
		const model = buildInlineRows([twoHunks], fullMode);

		expect(model.rows.some((row) => row.kind === "file-header")).toBe(false);
	});

	it("restarts the flat index at each file", () => {
		const second = file("src/other.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "only", 1, 1)]),
		]);

		const model = buildInlineRows([twoHunks, second], fullMode);

		const flat = model.rows
			.filter((row) => row.kind === "line")
			.map((row) => row.flatIndex);

		expect(flat).toEqual([0, 1, 2, 0]);
	});

	it("reports the widest line's display columns", () => {
		const wide = file("src/main.ts", [
			hunk("@@ -1,2 +1,2 @@", [
				line("Context", "short", 1, 1),
				line("Context", "a much longer line", 2, 2),
			]),
		]);

		const model = buildInlineRows([wide], fullMode);

		expect(model.columns).toEqual(["a much longer line".length]);
	});

	it("counts a tab to its stop when measuring the widest line", () => {
		const tabbed = file("src/main.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "\tx", 1, 1)]),
		]);

		const model = buildInlineRows([tabbed], fullMode);

		expect(model.columns).toEqual([5]);
	});

	it("counts a tab as one cell for the widest line when invisibles are shown", () => {
		const tabbed = file("src/main.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "\tx", 1, 1)]),
		]);

		const model = buildInlineRows([tabbed], { ...fullMode, invisibles: true });

		expect(model.columns).toEqual([2]);
	});

	it("sizes the gutter to the largest line number's digits plus one", () => {
		const deep = file("src/main.ts", [
			hunk("@@ -998,1 +1000,1 @@", [line("Context", "x", 998, 1000)]),
		]);

		const model = buildInlineRows([deep], fullMode);

		expect(model.gutterChars).toBe(5);
	});

	it("sizes the gutter for a file with no lines at all", () => {
		const model = buildInlineRows(
			[file("assets/logo.png", [], true)],
			fullMode,
		);

		expect(model.gutterChars).toBe(2);
	});

	it("lists every hunk once in document order, carrying its file path", () => {
		const second = file("src/other.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "only", 1, 1)]),
		]);

		const model = buildInlineRows([twoHunks, second], {
			...fullMode,
			content: "hunk",
		});

		expect(model.hunkNav.map((nav) => [nav.path, nav.hunkIndex])).toEqual([
			["src/main.ts", 0],
			["src/main.ts", 1],
			["src/other.ts", 0],
		]);
	});

	it("points each hunk at its header row in hunk mode", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		const kinds = model.hunkNav.map((nav) => model.rows[nav.rowIndex].kind);

		expect(kinds).toEqual(["hunk-header", "hunk-header"]);
		expect(model.hunkNav.map((nav) => nav.rowIndex)).toEqual([0, 3]);
	});

	it("points each hunk at its first line row in full mode", () => {
		const model = buildInlineRows([twoHunks], fullMode);

		const kinds = model.hunkNav.map((nav) => model.rows[nav.rowIndex].kind);

		expect(kinds).toEqual(["line", "line"]);
		expect(model.hunkNav.map((nav) => nav.rowIndex)).toEqual([0, 2]);
	});

	it("keeps the flat index continuous across a hunk header", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		const flat = model.rows
			.filter((row) => row.kind === "line")
			.map((row) => row.flatIndex);

		expect(flat).toEqual([0, 1, 2]);
	});
});

// One context line, two deletes and one add: the pairing puts the context on
// both sides, marries the first delete to the add, and leaves the second delete
// facing a phantom.
const pairable = file("src/main.ts", [
	hunk("@@ -1,4 +1,2 @@", [
		line("Context", "first", 1, 1),
		line("Delete", "old a", 2, null),
		line("Delete", "old b", 3, null),
		line("Add", "new a", null, 2),
	]),
]);

describe("buildSplitRows", () => {
	it("emits one pair row per paired line, phantoms included", () => {
		const model = buildSplitRows([pairable], fullMode);

		const sides = model.rows.map((row) =>
			row.kind === "pair"
				? [row.row.left?.lineIndex ?? null, row.row.right?.lineIndex ?? null]
				: row.kind,
		);

		expect(sides).toEqual([
			[0, 0],
			[1, 3],
			[2, null],
		]);
	});

	it("precedes each hunk's pairs with a header row in hunk mode", () => {
		const model = buildSplitRows([twoHunks], { ...fullMode, content: "hunk" });

		expect(model.rows.map((row) => row.kind)).toEqual([
			"hunk-header",
			"pair",
			"pair",
			"hunk-header",
			"pair",
		]);
	});

	it("pairs within each hunk, so a pair reports the hunk it belongs to", () => {
		const model = buildSplitRows([twoHunks], fullMode);

		expect(
			model.rows.map((row) => (row.kind === "pair" ? row.hunkIndex : null)),
		).toEqual([0, 0, 1]);
	});

	it("sizes the gutter to the largest line number's digits plus one", () => {
		const deep = file("src/main.ts", [
			hunk("@@ -998,1 +1000,1 @@", [line("Context", "x", 998, 1000)]),
		]);

		const model = buildSplitRows([deep], fullMode);

		expect(model.gutterChars).toBe(5);
	});

	it("emits a header row per file when the view shows one, and none without", () => {
		const withHeaders = buildSplitRows([pairable], {
			...fullMode,
			fileHeaders: true,
		});

		expect(withHeaders.rows[0].kind).toBe("file-header");
		expect(
			buildSplitRows([pairable], fullMode).rows.some(
				(row) => row.kind === "file-header",
			),
		).toBe(false);
	});

	it("emits only the header row for a collapsed file", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			fileHeaders: true,
			collapsed: new Set(["src/main.ts"]),
		});

		expect(model.rows.map((row) => row.kind)).toEqual(["file-header"]);
	});

	it("writes a binary file's row with its size on each side", () => {
		const binary = {
			...file("assets/logo.png", [], true),
			old_size: 6,
			new_size: 8,
			old_id: null,
			new_id: null,
		};

		const model = buildSplitRows([binary], { ...fullMode, fileHeaders: true });

		expect(model.rows[1]).toEqual({
			kind: "binary",
			path: "assets/logo.png",
			text: "Binary file, 6 bytes → 8 bytes",
		});
	});

	it("emits a header row and a binary row, and no pairs, for a binary file", () => {
		const binary = file("assets/logo.png", [], true);

		const model = buildSplitRows([binary], { ...fullMode, fileHeaders: true });

		expect(model.rows.map((row) => row.kind)).toEqual([
			"file-header",
			"binary",
		]);
	});

	it("emits a comment row after the pair its thread anchors to, keyed by the right side", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			comments: [thread("t1", "New", 2, 2)],
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"pair",
			"pair",
			"comment",
			"pair",
		]);
		const comment = model.rows[2];
		expect(
			comment.kind === "comment" && [
				comment.hunkIndex,
				comment.lineIndex,
				comment.flatIndex,
			],
		).toEqual([0, 3, 3]);
	});

	it("keys a comment row by the left side when the pair has no right side", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			comments: [thread("t1", "Old", 3, 3)],
		});

		const comment = model.rows.find((row) => row.kind === "comment");

		expect(
			comment?.kind === "comment" && [comment.lineIndex, comment.flatIndex],
		).toEqual([2, 2]);
	});

	it("holds both sides' threads for one pair in a single comment row", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			comments: [thread("tNew", "New", 2, 2), thread("tOld", "Old", 2, 2)],
		});

		const comments = model.rows.filter((row) => row.kind === "comment");

		expect(comments).toHaveLength(1);
		expect(
			comments[0].kind === "comment" && comments[0].threads.map((t) => t.id),
		).toEqual(["tNew", "tOld"]);
	});

	it("removes a comment row when its threads do not match the selected filter", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			reviewFilter: { states: ["open"], stale: true },
			comments: [{ ...thread("t1", "New", 2, 2), state: "done" }],
		});

		expect(model.rows.some((row) => row.kind === "comment")).toBe(false);
	});

	it("omits comment rows while every thread is hidden", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			reviewFilter: "none",
			comments: [thread("t1", "New", 2, 2)],
		});

		expect(model.rows.some((row) => row.kind === "comment")).toBe(false);
	});

	it("marks each side's threads on the side they start from", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			comments: [thread("tNew", "New", 2, 2), thread("tOld", "Old", 3, 3)],
		});

		const pairs = model.rows.filter((row) => row.kind === "pair");

		expect(pairs.map((row) => [row.markerLeft, row.markerRight])).toMatchObject(
			[
				[null, null],
				[null, { count: 1, tone: "open" }],
				[{ count: 1, tone: "open" }, null],
			],
		);
	});

	it("reports the widest old-side and new-side content as two column entries", () => {
		const lopsided = file("src/main.ts", [
			hunk("@@ -1,2 +1,2 @@", [
				line("Delete", "an old line that runs long", 1, null),
				line("Add", "new", null, 1),
			]),
		]);

		const model = buildSplitRows([lopsided], fullMode);

		expect(model.columns).toEqual(["an old line that runs long".length, 3]);
	});

	it("counts a tab as one cell per side when invisibles are shown", () => {
		const tabbed = file("src/main.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "\tx", 1, 1)]),
		]);

		expect(buildSplitRows([tabbed], fullMode).columns).toEqual([5, 5]);
		expect(
			buildSplitRows([tabbed], { ...fullMode, invisibles: true }).columns,
		).toEqual([2, 2]);
	});

	it("carries each pair's own two column counts, zero for a phantom side", () => {
		const model = buildSplitRows([pairable], fullMode);

		const counts = model.rows.map((row) =>
			row.kind === "pair" ? [row.leftColumns, row.rightColumns] : null,
		);

		expect(counts).toEqual([
			["first".length, "first".length],
			["old a".length, "new a".length],
			["old b".length, 0],
		]);
	});
});

describe("rowIndexForLine", () => {
	it("finds a line's row past the comment rows its hunk carries before it", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			content: "hunk",
			comments: [thread("t1", "New", 1, 1)],
		});

		const index = rowIndexForLine(model, "src/main.ts", 0, 1);

		const row = model.rows[index];
		expect(row.kind === "line" && row.lineIndex).toBe(1);
		expect(model.rows[index - 1].kind).toBe("comment");
	});

	it("resolves a line in a later file rather than the same hunk index in an earlier one", () => {
		const second = file("src/other.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "only", 1, 1)]),
		]);

		const model = buildInlineRows([twoHunks, second], {
			...fullMode,
			content: "hunk",
		});

		const index = rowIndexForLine(model, "src/other.ts", 0, 0);

		const row = model.rows[index];
		expect(row.kind === "line" && row.path).toBe("src/other.ts");
	});

	it("reports no row for a line the model never rendered", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			content: "hunk",
			collapsed: new Set(["src/main.ts"]),
		});

		expect(rowIndexForLine(model, "src/main.ts", 0, 0)).toBe(-1);
	});

	it("finds the pair row carrying a line on its left side", () => {
		const model = buildSplitRows([pairable], { ...fullMode, content: "hunk" });

		const index = rowIndexForLine(model, "src/main.ts", 0, 2);

		const row = model.rows[index];
		expect(row.kind === "pair" && row.row.left?.lineIndex).toBe(2);
	});

	it("finds the pair row carrying a line on its right side", () => {
		const model = buildSplitRows([pairable], { ...fullMode, content: "hunk" });

		const index = rowIndexForLine(model, "src/main.ts", 0, 3);

		const row = model.rows[index];
		expect(row.kind === "pair" && row.row.right?.lineIndex).toBe(3);
	});
});

describe("readingLineAt", () => {
	it("names the first line at or after a row by its file and numbers", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		expect(readingLineAt(model, 0)).toEqual({
			path: "src/main.ts",
			oldLine: 1,
			newLine: 1,
		});
	});

	it("reads a pair row's old number from its left side and its new from its right", () => {
		const model = buildSplitRows([pairable], { ...fullMode, content: "hunk" });

		expect(readingLineAt(model, 2)).toEqual({
			path: "src/main.ts",
			oldLine: 2,
			newLine: 2,
		});
	});
});

// A whole file with two runs of changes: lines 2-3 and line 6.
const twoRuns = file("src/main.ts", [
	hunk("@@ -1,6 +1,6 @@", [
		line("Context", "one", 1, 1),
		line("Delete", "two", 2, null),
		line("Add", "two!", null, 2),
		line("Context", "three", 3, 3),
		line("Context", "four", 4, 4),
		line("Add", "five", null, 5),
	]),
]);

describe("stepRows", () => {
	it("steps between hunks when the rows show hunks", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		expect(stepRows(model, "hunk")).toEqual([0, 3]);
	});

	it("steps between runs of changed lines when the rows show the file whole", () => {
		const model = buildInlineRows([twoRuns], fullMode);

		expect(stepRows(model, "full")).toEqual([1, 5]);
	});

	it("counts a side-by-side row with a change on either side as changed", () => {
		const model = buildSplitRows([twoRuns], fullMode);

		expect(stepRows(model, "full")).toEqual([1, 4]);
	});
});

describe("changeRunEnd", () => {
	it("ends the run at the first unchanged row", () => {
		const model = buildInlineRows([twoRuns], fullMode);

		expect(changeRunEnd(model, 1)).toBe(3);
		expect(changeRunEnd(model, 5)).toBe(6);
	});
});

describe("rowIndexForReadingLine", () => {
	it("finds the line in another layout's rows", () => {
		const inline = buildInlineRows([pairable], {
			...fullMode,
			content: "hunk",
		});
		const split = buildSplitRows([pairable], { ...fullMode, content: "hunk" });
		const reading = readingLineAt(
			inline,
			inline.rows.findIndex(
				(row) => row.kind === "line" && row.line.content === "new a",
			),
		);
		if (!reading) throw new Error("the inline rows hold no line");

		const index = rowIndexForReadingLine(split, reading);

		const row = split.rows[index];
		expect(row.kind === "pair" && row.row.right?.line.content).toBe("new a");
	});

	it("falls forward to the next line the rows show", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		const index = rowIndexForReadingLine(model, {
			path: "src/main.ts",
			oldLine: 5,
			newLine: 5,
		});

		const row = model.rows[index];
		expect(row.kind === "line" && row.line.content).toBe("third");
	});

	it("finds a removed line by its old number", () => {
		const model = buildInlineRows([pairable], { ...fullMode, content: "hunk" });

		const index = rowIndexForReadingLine(model, {
			path: "src/main.ts",
			oldLine: 3,
			newLine: null,
		});

		const row = model.rows[index];
		expect(row.kind === "line" && row.line.content).toBe("old b");
	});

	it.each([
		{ side: "new", newLine: 6, expected: 2 },
		{ side: "old", newLine: null, expected: 3 },
	])(
		"uses the last line on the $side side of the reading file",
		({ newLine, expected }) => {
			const otherFile = { ...pairable, path: "src/other.ts" };
			const model = buildSplitRows([pairable, otherFile], {
				...fullMode,
				content: "hunk",
			});

			const index = rowIndexForReadingLine(model, {
				path: pairable.path,
				oldLine: 7,
				newLine,
			});

			expect(index).toBe(expected);
		},
	);

	it("reports no row for a file the rows do not hold", () => {
		const model = buildInlineRows([twoHunks], { ...fullMode, content: "hunk" });

		expect(
			rowIndexForReadingLine(model, {
				path: "src/other.ts",
				oldLine: 1,
				newLine: 1,
			}),
		).toBe(-1);
	});
});

describe("buildSplitRows navigation", () => {
	it("points each hunk at its header row in hunk mode", () => {
		const model = buildSplitRows([twoHunks], { ...fullMode, content: "hunk" });

		expect(model.hunkNav.map((nav) => [nav.path, nav.hunkIndex])).toEqual([
			["src/main.ts", 0],
			["src/main.ts", 1],
		]);
		expect(model.hunkNav.map((nav) => model.rows[nav.rowIndex].kind)).toEqual([
			"hunk-header",
			"hunk-header",
		]);
	});

	it("points each hunk at its first pair row in full mode", () => {
		const model = buildSplitRows([twoHunks], fullMode);

		expect(model.hunkNav.map((nav) => model.rows[nav.rowIndex].kind)).toEqual([
			"pair",
			"pair",
		]);
		expect(model.hunkNav.map((nav) => nav.rowIndex)).toEqual([0, 2]);
	});
});

const metrics = { charWidthPx: 8, lineHeightPx: 18, monospace: true };

describe("rowHeights", () => {
	it("returns one height per row", () => {
		const model = buildInlineRows([twoHunks], fullMode);

		expect(rowHeights(model, metrics, 80, false)).toHaveLength(3);
	});

	it("gives every line one line height when wrap is off", () => {
		const long = file("src/main.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "x".repeat(200), 1, 1)]),
		]);
		const model = buildInlineRows([long], fullMode);

		expect(rowHeights(model, metrics, 10, false)).toEqual([18]);
	});

	it("gives a wrapped line one line height per visual line", () => {
		const long = file("src/main.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "x".repeat(25), 1, 1)]),
		]);
		const model = buildInlineRows([long], fullMode);

		expect(rowHeights(model, metrics, 10, true)).toEqual([54]);
	});

	it("counts a wrapped line's tab to its stop", () => {
		const tabbed = file("src/main.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "\t\t\t", 1, 1)]),
		]);
		const model = buildInlineRows([tabbed], fullMode);

		expect(rowHeights(model, metrics, 4, true)).toEqual([54]);
	});

	it("gives a group of comments one live row key", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [thread("t1", "New", 2, 2), thread("t2", "New", 2, 2)],
		});

		expect(rowHeights(model, metrics, 80, false)).toEqual([
			18,
			18,
			expect.stringMatching(/^comment:/),
			18,
		]);
	});

	it("takes each fixed row shape's height from its declared token", () => {
		const binary = file("assets/logo.png", [], true);
		const model = buildInlineRows([binary, twoHunks], {
			...fullMode,
			content: "hunk",
			fileHeaders: true,
		});

		const heights = rowHeights(model, metrics, 80, false);

		expect(heights.slice(0, 3)).toEqual([
			FIXED_ROW_HEIGHTS.fileHeader,
			FIXED_ROW_HEIGHTS.binary,
			FIXED_ROW_HEIGHTS.fileHeader,
		]);
	});

	it.each([false, true])(
		"never predicts a wrapped row shorter than its columns need, invisibles %s",
		(invisibles) => {
			const awkward = file("src/awkward.ts", [
				hunk("@@ -1,5 +1,5 @@", [
					line("Context", "\tindented", 1, 1),
					line("Context", "trailing   ", 2, 2),
					line("Context", "x".repeat(120), 3, 3),
					line("Context", "", 4, 4),
					line("Context", "\t\tdeep\tnested", 5, 5),
				]),
			]);
			const model = buildInlineRows([awkward], { ...fullMode, invisibles });

			const heights = rowHeights(model, metrics, 10, true);

			for (const [index, row] of model.rows.entries()) {
				if (row.kind !== "line") continue;
				const needed =
					Math.max(
						1,
						Math.ceil(displayColumns(row.line.content, 4, invisibles) / 10),
					) * metrics.lineHeightPx;
				expect(heights[index]).toBeGreaterThanOrEqual(needed);
			}
		},
	);

	it("gives a pair row one line height when wrap is off", () => {
		const model = buildSplitRows([pairable], fullMode);

		expect(rowHeights(model, metrics, 3, false)).toEqual([18, 18, 18]);
	});

	it("gives a wrapped pair row the taller of its two sides", () => {
		const lopsided = file("src/main.ts", [
			hunk("@@ -1,2 +1,2 @@", [
				line("Delete", "x".repeat(25), 1, null),
				line("Add", "y".repeat(5), null, 1),
			]),
		]);
		const model = buildSplitRows([lopsided], fullMode);

		expect(rowHeights(model, metrics, 10, true)).toEqual([54]);
	});

	it("needs nothing probed for a hunk header", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			content: "hunk",
		});

		const heights = rowHeights(model, metrics, 80, false);

		expect(heights[0]).toBe(FIXED_ROW_HEIGHTS.hunkHeader);
	});
});

// A current-file diff is every line of the file as Context, and `current_file_diff`
// gives each line the same number on both sides. A pinned thread must still land
// once: a side-blind rule would hand two rows the same key.
const wholeFile = file("src/main.ts", [
	hunk("@@ -1,4 +1,4 @@", [
		line("Context", "first", 1, 1),
		line("Context", "second", 2, 2),
		line("Context", "third", 3, 3),
		line("Context", "fourth", 4, 4),
	]),
]);

function withPin(threads: Thread[]): BuildOptions {
	return { ...fullMode, comments: threads, reviewFilter: ALL_THREADS };
}

describe("buildInlineRows with a content-pinned thread", () => {
	it("hangs the comment row under the line the backend resolved", () => {
		const model = buildInlineRows(
			[wholeFile],
			withPin([
				aPinnedThread({
					filePath: "src/main.ts",
					id: "p1",
					startLine: 2,
					endLine: 2,
					resolvedStartLine: 2,
				}),
			]),
		);

		const kinds = model.rows.map((row) => row.kind);
		expect(kinds).toEqual(["line", "line", "comment", "line", "line"]);
	});

	it("carries the thread once, not once per side", () => {
		const p1 = aPinnedThread({
			filePath: "src/main.ts",
			id: "p1",
			startLine: 2,
			endLine: 2,
			resolvedStartLine: 2,
		});

		const model = buildInlineRows([wholeFile], withPin([p1]));

		const comment = model.rows.find((row) => row.kind === "comment");
		expect(comment?.kind === "comment" && comment.threads).toEqual([p1]);
	});

	it("hangs a multi-line pin on its last line, as an anchored thread does", () => {
		const model = buildInlineRows(
			[wholeFile],
			withPin([
				aPinnedThread({
					filePath: "src/main.ts",
					id: "p1",
					startLine: 2,
					endLine: 3,
					resolvedStartLine: 2,
				}),
			]),
		);

		const kinds = model.rows.map((row) => row.kind);
		expect(kinds).toEqual(["line", "line", "line", "comment", "line"]);
	});

	it("follows the block down the file when the backend resolves it lower", () => {
		const model = buildInlineRows(
			[wholeFile],
			withPin([
				aPinnedThread({
					filePath: "src/main.ts",
					id: "p1",
					startLine: 2,
					endLine: 2,
					resolvedStartLine: 4,
				}),
			]),
		);

		const kinds = model.rows.map((row) => row.kind);
		expect(kinds).toEqual(["line", "line", "line", "line", "comment"]);
	});

	it("emits no comment row when the file no longer holds the block", () => {
		const model = buildInlineRows(
			[wholeFile],
			withPin([
				aPinnedThread({
					filePath: "src/main.ts",
					id: "p1",
					startLine: 2,
					endLine: 2,
					resolvedStartLine: null,
				}),
			]),
		);

		expect(model.rows.every((row) => row.kind === "line")).toBe(true);
	});

	it("marks the pinned block where it starts", () => {
		const model = buildInlineRows(
			[wholeFile],
			withPin([
				aPinnedThread({
					filePath: "src/main.ts",
					id: "p1",
					startLine: 2,
					endLine: 3,
					resolvedStartLine: 2,
				}),
			]),
		);

		const markers = model.rows
			.filter((row) => row.kind === "line")
			.map((row) => row.kind === "line" && row.marker);
		expect(markers).toMatchObject([
			null,
			{ count: 1, tone: "open" },
			null,
			null,
		]);
	});
});

describe("buildSplitRows with a content-pinned thread", () => {
	it("emits the comment row once, not once per side", () => {
		const p1 = aPinnedThread({
			filePath: "src/main.ts",
			id: "p1",
			startLine: 2,
			endLine: 2,
			resolvedStartLine: 2,
		});

		const model = buildSplitRows([wholeFile], withPin([p1]));

		const comments = model.rows.filter((row) => row.kind === "comment");
		expect(comments.length).toBe(1);
		expect(comments[0]?.kind === "comment" && comments[0].threads).toEqual([
			p1,
		]);
	});

	it("marks a multi-line pin where it starts, on the right-hand side", () => {
		const model = buildSplitRows(
			[wholeFile],
			withPin([
				aPinnedThread({
					filePath: "src/main.ts",
					id: "p1",
					startLine: 2,
					endLine: 3,
					resolvedStartLine: 2,
				}),
			]),
		);

		const markers = model.rows
			.filter((row) => row.kind === "pair")
			.map((row) => row.kind === "pair" && row.markerRight);
		expect(markers).toMatchObject([
			null,
			{ count: 1, tone: "open" },
			null,
			null,
		]);
	});
});

describe("the composer row", () => {
	const onNewTwo = { path: "src/main.ts", side: "New" as const, endLine: 2 };

	it("sits under the last line the comment covers", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			composer: onNewTwo,
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"line",
			"line",
			"composer",
			"line",
		]);
	});

	it("sits under the threads already hanging on that line", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [thread("t1", "New", 2, 2)],
			composer: onNewTwo,
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"line",
			"line",
			"comment",
			"composer",
			"line",
		]);
	});

	it("matches the line on the side the comment is on", () => {
		const model = buildInlineRows([pairable], {
			...fullMode,
			composer: { path: "src/main.ts", side: "Old", endLine: 2 },
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"line",
			"line",
			"composer",
			"line",
			"line",
		]);
	});

	it("stays out of another file's diff", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			composer: { ...onNewTwo, path: "src/other.ts" },
		});

		expect(model.rows.some((row) => row.kind === "composer")).toBe(false);
	});

	it("sits under the split row holding that line on its side", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			composer: { path: "src/main.ts", side: "Old", endLine: 3 },
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"pair",
			"pair",
			"pair",
			"composer",
		]);
	});

	it("takes the height the composer declares", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			composer: onNewTwo,
		});

		expect(rowHeights(model, metrics, 80, false)[2]).toBe(
			FIXED_ROW_HEIGHTS.composer,
		);
	});
});

describe("a whole-file thread", () => {
	const onTheFile: Thread = { ...thread("w1", "New", 1, 9), whole_file: true };

	it("hangs above the file's first line rather than under its last", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			fileHeaders: true,
			comments: [onTheFile],
		});

		expect(
			model.rows.map((row) =>
				row.kind === "comment" ? row.threads.map((t) => t.id) : row.kind,
			),
		).toEqual(["file-header", ["w1"], "line", "line", "line"]);
	});

	it("marks none of the file's lines", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [onTheFile],
		});

		const lines = model.rows.filter((row) => row.kind === "line");
		expect(lines.map((row) => row.kind === "line" && row.marker)).toEqual([
			null,
			null,
			null,
		]);
	});

	it("hangs above the first pair in the split view", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			comments: [onTheFile],
		});

		expect(
			model.rows.map((row) =>
				row.kind === "comment" ? row.threads.map((t) => t.id) : row.kind,
			),
		).toEqual([["w1"], "pair", "pair", "pair"]);
	});

	it("stays hidden while every thread is", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			reviewFilter: "none",
			comments: [onTheFile],
		});

		expect(model.rows.map((row) => row.kind)).toEqual(["line", "line", "line"]);
	});

	it("stays hidden when the review filter leaves it out", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			reviewFilter: { states: ["open"], stale: true },
			comments: [{ ...onTheFile, state: "done" }],
		});

		expect(model.rows.map((row) => row.kind)).toEqual(["line", "line", "line"]);
	});

	it("hangs above a whole-file composer opened on the same file", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			comments: [onTheFile],
			composer: {
				path: "src/main.ts",
				side: "New",
				endLine: 3,
				wholeFile: true,
			},
		});

		expect(model.rows.map((row) => row.kind).slice(0, 2)).toEqual([
			"comment",
			"composer",
		]);
	});

	it("hangs above only the file it is about", () => {
		const other = file("src/other.ts", [
			hunk("@@ -1,1 +1,1 @@", [line("Context", "elsewhere", 1, 1)]),
		]);

		const model = buildInlineRows([other, twoHunks], {
			...fullMode,
			fileHeaders: true,
			comments: [onTheFile],
		});

		expect(
			model.rows.map((row) =>
				row.kind === "comment" ? row.threads.map((t) => t.id) : row.kind,
			),
		).toEqual([
			"file-header",
			"line",
			"file-header",
			["w1"],
			"line",
			"line",
			"line",
		]);
	});
});

describe("the whole-file composer row", () => {
	const onTheFile = {
		path: "src/main.ts",
		side: "New" as const,
		endLine: 3,
		wholeFile: true,
	};

	it("opens above the file's first line rather than under its last", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			fileHeaders: true,
			composer: onTheFile,
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"file-header",
			"composer",
			"line",
			"line",
			"line",
		]);
	});

	it("opens above the first pair in the split view", () => {
		const model = buildSplitRows([pairable], {
			...fullMode,
			composer: { ...onTheFile, endLine: 2 },
		});

		expect(model.rows.map((row) => row.kind)).toEqual([
			"composer",
			"pair",
			"pair",
			"pair",
		]);
	});

	it("is held by a diff that shows the file", () => {
		expect(diffHoldsComposer([twoHunks], onTheFile, new Set())).toBe(true);
	});

	it("is not held while the file is collapsed", () => {
		expect(
			diffHoldsComposer([twoHunks], onTheFile, new Set(["src/main.ts"])),
		).toBe(false);
	});
});

describe("the marker column", () => {
	it("is reserved with no thread in view, so the add control has room", () => {
		expect(buildInlineRows([twoHunks], fullMode).markerChars).toBe(3);
	});

	it("is reserved in the split view too", () => {
		expect(buildSplitRows([pairable], fullMode).markerChars).toBe(3);
	});

	it("keeps its width while every thread is hidden", () => {
		const model = buildInlineRows([twoHunks], {
			...fullMode,
			reviewFilter: "none",
			comments: [thread("t1", "New", 2, 2)],
		});

		expect(model.markerChars).toBe(3);
	});
});

describe("a thread on a line no hunk shows", () => {
	const apart = file("src/main.ts", [
		hunk("@@ -4,1 +4,4 @@", [
			line("Context", "four", 4, 4),
			line("Add", "five", null, 5),
			line("Add", "six", null, 6),
			line("Add", "seven", null, 7),
		]),
		hunk("@@ -9,1 +12,1 @@", [line("Context", "twelve", 9, 12)]),
	]);
	const hunkMode: BuildOptions = { ...fullMode, content: "hunk" };

	function shape(options: BuildOptions, build = buildInlineRows) {
		return build([apart], options).rows.map((row) =>
			row.kind === "comment" ? row.threads.map((t) => t.id) : row.kind,
		);
	}

	it("is drawn between the two hunks its line falls between", () => {
		const rows = shape({ ...hunkMode, comments: [thread("t1", "New", 9, 9)] });

		expect(rows).toEqual([
			"hunk-header",
			"line",
			"line",
			"line",
			"line",
			["t1"],
			"hunk-header",
			"line",
		]);
	});

	it("is drawn above the first hunk when its line comes before it", () => {
		const rows = shape({ ...hunkMode, comments: [thread("t1", "New", 2, 2)] });

		expect(rows.slice(0, 2)).toEqual([["t1"], "hunk-header"]);
	});

	it("is drawn after the last hunk when its line comes after it", () => {
		const rows = shape({
			...hunkMode,
			comments: [thread("t1", "New", 20, 20)],
		});

		expect(rows.slice(-2)).toEqual(["line", ["t1"]]);
	});

	it("is placed by the old file's numbers when it sits on the old side", () => {
		const betweenOnTheNewSideAfterOnTheOld = 10;
		const rows = shape({
			...hunkMode,
			comments: [
				thread(
					"t1",
					"Old",
					betweenOnTheNewSideAfterOnTheOld,
					betweenOnTheNewSideAfterOnTheOld,
				),
			],
		});

		expect(rows.slice(-2)).toEqual(["line", ["t1"]]);
	});

	it("is not bounded by a hunk with no line on its side", () => {
		const addedOnly = file("src/main.ts", [
			hunk("@@ -0,0 +1,2 @@", [
				line("Add", "one", null, 1),
				line("Add", "two", null, 2),
			]),
			hunk("@@ -10,1 +12,1 @@", [line("Context", "ten", 10, 12)]),
		]);

		const model = buildInlineRows([addedOnly], {
			...hunkMode,
			comments: [thread("t1", "Old", 3, 3)],
		});

		expect(
			model.rows.map((row) =>
				row.kind === "comment" ? row.threads.map((t) => t.id) : row.kind,
			),
		).toEqual(["hunk-header", "line", "line", ["t1"], "hunk-header", "line"]);
	});

	it("is drawn in line order with the other threads in its gap", () => {
		const rows = shape({
			...hunkMode,
			comments: [thread("t11", "New", 11, 11), thread("t9", "New", 9, 9)],
		});

		expect(rows.slice(5, 7)).toEqual([["t9", "t11"], "hunk-header"]);
	});

	it("is placed by its last line when its first line is shown", () => {
		const rows = shape({ ...hunkMode, comments: [thread("t1", "New", 7, 9)] });

		expect(rows.slice(4, 7)).toEqual(["line", ["t1"], "hunk-header"]);
	});

	it("is left out when the review filter hides it", () => {
		const rows = shape({
			...hunkMode,
			reviewFilter: { states: ["open"], stale: true },
			comments: [{ ...thread("t1", "New", 9, 9), state: "done" }],
		});

		expect(rows).not.toContainEqual(["t1"]);
	});

	it("keeps each hunk's navigation on its header row", () => {
		const model = buildInlineRows([apart], {
			...hunkMode,
			comments: [thread("t1", "New", 9, 9)],
		});

		const targets = model.hunkNav.map((nav) => model.rows[nav.rowIndex].kind);

		expect(targets).toEqual(["hunk-header", "hunk-header"]);
	});

	it("is drawn between the two hunks in the split view", () => {
		const rows = shape(
			{ ...hunkMode, comments: [thread("t1", "New", 9, 9)] },
			buildSplitRows,
		);

		expect(rows.slice(-3)).toEqual([["t1"], "hunk-header", "pair"]);
	});

	it("is drawn after the last hunk in the split view", () => {
		const rows = shape(
			{ ...hunkMode, comments: [thread("t1", "New", 20, 20)] },
			buildSplitRows,
		);

		expect(rows.slice(-2)).toEqual(["pair", ["t1"]]);
	});

	it("is left out of the split view when the review filter hides it", () => {
		const rows = shape(
			{
				...hunkMode,
				reviewFilter: { states: ["open"], stale: true },
				comments: [{ ...thread("t1", "New", 9, 9), state: "done" }],
			},
			buildSplitRows,
		);

		expect(rows).not.toContainEqual(["t1"]);
	});

	it("keeps each hunk's split navigation on its header row", () => {
		const model = buildSplitRows([apart], {
			...hunkMode,
			comments: [thread("t1", "New", 9, 9)],
		});

		const targets = model.hunkNav.map((nav) => model.rows[nav.rowIndex].kind);

		expect(targets).toEqual(["hunk-header", "hunk-header"]);
	});

	describe("when a hunk shows its line", () => {
		it("is drawn once, under that line", () => {
			const rows = shape({
				...hunkMode,
				comments: [thread("t1", "New", 6, 6)],
			});

			expect(rows).toEqual([
				"hunk-header",
				"line",
				"line",
				"line",
				["t1"],
				"line",
				"hunk-header",
				"line",
			]);
		});

		it("is drawn once, under that line, on the old side too", () => {
			const rows = shape({
				...hunkMode,
				comments: [thread("t1", "Old", 9, 9)],
			});

			expect(rows).toEqual([
				"hunk-header",
				"line",
				"line",
				"line",
				"line",
				"hunk-header",
				"line",
				["t1"],
			]);
		});
	});
});
