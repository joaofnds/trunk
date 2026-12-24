import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	PATH,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	pairable,
	rowOptions,
	rowsOf,
	shapesOf,
	threadOn,
	twoHunks,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { aPinnedThread } from "../../__tests__/helpers/thread-fixture.js";
import type { Thread } from "../command-replies.js";
import {
	type BuildOptions,
	buildInlineRows,
	buildSplitRows,
} from "./build-diff-rows.js";

const OPEN_ONLY = { states: ["open" as const], stale: true };

const LAYOUTS = [
	{ name: "inline", build: buildInlineRows, code: "line" },
	{ name: "side by side", build: buildSplitRows, code: "pair" },
];

describe.each(LAYOUTS)("a thread drawn $name", ({ build, code }) => {
	const shapes = (options: Partial<BuildOptions>) =>
		shapesOf(build([twoHunks], rowOptions(options)));

	it("hangs under the last line it is about", () => {
		expect(shapes({ comments: [threadOn("t1", "New", 1, 2)] })).toEqual([
			code,
			code,
			["t1"],
			code,
		]);
	});

	it("shares one row with the others that end on its line", () => {
		const comments = [threadOn("t1", "New", 2), threadOn("t2", "New", 2)];

		expect(shapes({ comments })).toEqual([code, code, ["t1", "t2"], code]);
	});

	it("is left out when the review filter does not match it", () => {
		const done: Thread = { ...threadOn("t1", "New", 2), state: "done" };

		expect(shapes({ reviewFilter: OPEN_ONLY, comments: [done] })).toEqual([
			code,
			code,
			code,
		]);
	});

	it("is left out while every thread is hidden", () => {
		const comments = [threadOn("t1", "New", 2)];

		expect(shapes({ reviewFilter: "none", comments })).toEqual([
			code,
			code,
			code,
		]);
	});

	it("keeps the marker column's width while every thread is hidden", () => {
		const { markerChars } = build(
			[twoHunks],
			rowOptions({
				reviewFilter: "none",
				comments: [threadOn("t1", "New", 2)],
			}),
		);

		expect(markerChars).toBe(3);
	});

	it("stays with its file when another has the same line numbers", () => {
		const twin = { ...twoHunks, path: "src/other.ts" };
		const model = build(
			[twin, twoHunks],
			rowOptions({
				content: "hunk",
				comments: [threadOn("shown", "New", 2), threadOn("gap", "Old", 4)],
			}),
		);

		expect(
			rowsOf(model, "comment").map(({ path, threads }) => [
				path,
				threads[0].id,
			]),
		).toEqual([
			[PATH, "shown"],
			[PATH, "gap"],
		]);
	});
});

describe("a thread drawn inline", () => {
	it("takes the indices of the line it hangs under", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ comments: [threadOn("t1", "New", 9)] }),
		);

		expect(rowsOf(model, "comment")).toMatchObject([
			{ hunkIndex: 1, lineIndex: 0, flatIndex: 2 },
		]);
	});

	it("marks the line it starts on with how many start there and their most urgent state", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({
				comments: [
					threadOn("t1", "New", 1, 2),
					{ ...threadOn("t2", "New", 2), state: "done" },
					{ ...threadOn("t3", "New", 2), state: "dismissed" },
				],
			}),
		);

		expect(rowsOf(model, "line").map(({ marker }) => marker)).toMatchObject([
			{ count: 1, tone: "open" },
			{ count: 2, tone: "done" },
			null,
		]);
	});

	it("is not counted by the marker when the review filter hides it", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({
				reviewFilter: OPEN_ONLY,
				comments: [
					threadOn("t1", "New", 2),
					{ ...threadOn("t2", "New", 2), state: "done" },
				],
			}),
		);

		expect(rowsOf(model, "line").map(({ marker }) => marker)).toMatchObject([
			null,
			{ count: 1, tone: "open" },
			null,
		]);
	});
});

describe("a thread drawn side by side", () => {
	it("takes the indices of the new side's line in its pair", () => {
		const model = buildSplitRows(
			[pairable],
			rowOptions({ comments: [threadOn("t1", "New", 2)] }),
		);

		expect(shapesOf(model)).toEqual(["pair", "pair", ["t1"], "pair"]);
		expect(rowsOf(model, "comment")).toMatchObject([
			{ hunkIndex: 0, lineIndex: 3, flatIndex: 3 },
		]);
	});

	it("takes the old side's indices where the pair has no new line", () => {
		const model = buildSplitRows(
			[pairable],
			rowOptions({ comments: [threadOn("t1", "Old", 3)] }),
		);

		expect(rowsOf(model, "comment")).toMatchObject([
			{ lineIndex: 2, flatIndex: 2 },
		]);
	});

	it("shares one row with a thread on the pair's other side", () => {
		const model = buildSplitRows(
			[pairable],
			rowOptions({
				comments: [threadOn("old", "Old", 2), threadOn("new", "New", 2)],
			}),
		);

		expect(shapesOf(model)).toEqual(["pair", "pair", ["new", "old"], "pair"]);
	});

	it("marks the side it starts on", () => {
		const model = buildSplitRows(
			[pairable],
			rowOptions({
				comments: [threadOn("new", "New", 2), threadOn("old", "Old", 3)],
			}),
		);

		expect(
			rowsOf(model, "pair").map((row) => [row.markerLeft, row.markerRight]),
		).toMatchObject([
			[null, null],
			[null, { count: 1, tone: "open" }],
			[{ count: 1, tone: "open" }, null],
		]);
	});
});

// Every line of a file as it stands has the same number on both sides, so a
// thread on it could be drawn once per side.
describe("a thread pinned to a file's own content", () => {
	const wholeFile = changedFile([
		hunkWith("@@ -1,4 +1,4 @@", [
			unchanged("first", 1),
			unchanged("second", 2),
			unchanged("third", 3),
			unchanged("fourth", 4),
		]),
	]);

	function pinned(resolvedStartLine: number | null, endLine = 2): BuildOptions {
		const pin = { id: "p1", filePath: PATH, startLine: 2, endLine };
		return rowOptions({
			comments: [aPinnedThread({ ...pin, resolvedStartLine })],
		});
	}

	it.each(LAYOUTS)(
		"is drawn once, under the line its block was found on, $name",
		({ build, code }) => {
			expect(shapesOf(build([wholeFile], pinned(2)))).toEqual([
				code,
				code,
				["p1"],
				code,
				code,
			]);
		},
	);

	it("hangs under its block's last line", () => {
		const model = buildInlineRows([wholeFile], pinned(2, 3));

		expect(shapesOf(model)).toEqual(["line", "line", "line", ["p1"], "line"]);
	});

	it("follows its block down the file", () => {
		const model = buildInlineRows([wholeFile], pinned(4));

		expect(shapesOf(model)).toEqual(["line", "line", "line", "line", ["p1"]]);
	});

	it("is not drawn once the file has lost its block", () => {
		const model = buildInlineRows([wholeFile], pinned(null));

		expect(shapesOf(model)).toEqual(["line", "line", "line", "line"]);
	});

	it("marks the first line of its block", () => {
		const model = buildInlineRows([wholeFile], pinned(2, 3));

		expect(rowsOf(model, "line").map(({ marker }) => marker)).toMatchObject([
			null,
			{ count: 1, tone: "open" },
			null,
			null,
		]);
	});

	it("marks only the new side of its block's first line", () => {
		const model = buildSplitRows([wholeFile], pinned(2, 3));

		expect(rowsOf(model, "pair")[1]).toMatchObject({
			markerLeft: null,
			markerRight: { count: 1, tone: "open" },
		});
	});
});

describe("a whole-file thread", () => {
	const onTheFile: Thread = {
		...threadOn("w1", "New", 1, 9),
		whole_file: true,
	};

	it.each(LAYOUTS)(
		"hangs above the file's first line, $name",
		({ build, code }) => {
			const model = build(
				[twoHunks],
				rowOptions({ fileHeaders: true, comments: [onTheFile] }),
			);

			expect(shapesOf(model)).toEqual([
				"file-header",
				["w1"],
				code,
				code,
				code,
			]);
		},
	);

	it("marks none of the file's lines", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ comments: [onTheFile] }),
		);

		expect(rowsOf(model, "line").map(({ marker }) => marker)).toEqual([
			null,
			null,
			null,
		]);
	});

	it("is left out while every thread is hidden", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({ reviewFilter: "none", comments: [onTheFile] }),
		);

		expect(shapesOf(model)).toEqual(["line", "line", "line"]);
	});

	it("is left out when the review filter does not match it", () => {
		const model = buildInlineRows(
			[twoHunks],
			rowOptions({
				reviewFilter: OPEN_ONLY,
				comments: [{ ...onTheFile, state: "done" }],
			}),
		);

		expect(shapesOf(model)).toEqual(["line", "line", "line"]);
	});

	it("hangs above only the file it is about", () => {
		const twin = { ...twoHunks, path: "src/other.ts" };

		const model = buildInlineRows(
			[twin, twoHunks],
			rowOptions({ comments: [onTheFile] }),
		);

		expect(shapesOf(model)).toEqual([
			"line",
			"line",
			"line",
			["w1"],
			"line",
			"line",
			"line",
		]);
	});
});

describe("a thread on a line no hunk shows", () => {
	const apart = changedFile([
		hunkWith("@@ -4 +4,4 @@", [
			unchanged("four", 4),
			added("five", 5),
			added("six", 6),
			added("seven", 7),
		]),
		hunkWith("@@ -9 +12 @@", [unchanged("twelve", 9, 12)]),
	]);

	describe.each(LAYOUTS)("drawn $name", ({ build, code }) => {
		const drawn = (
			comments: readonly Thread[],
			reviewFilter: BuildOptions["reviewFilter"] = OPEN_ONLY,
		) =>
			build([apart], rowOptions({ content: "hunk", comments, reviewFilter }));

		it("sits between the two hunks its line falls between", () => {
			expect(shapesOf(drawn([threadOn("t1", "New", 9)]))).toEqual([
				"hunk-header",
				code,
				code,
				code,
				code,
				["t1"],
				"hunk-header",
				code,
			]);
		});

		it("sits above the first hunk when its line comes before it", () => {
			const shapes = shapesOf(drawn([threadOn("t1", "New", 2)]));

			expect(shapes.slice(0, 2)).toEqual([["t1"], "hunk-header"]);
		});

		it("sits after the last hunk when its line comes after it", () => {
			const shapes = shapesOf(drawn([threadOn("t1", "New", 20)]));

			expect(shapes.slice(-2)).toEqual([code, ["t1"]]);
		});

		it("is placed by the old file's numbers when it is on the old side", () => {
			const betweenHunksOnTheNewSideOnly = 10;

			const shapes = shapesOf(
				drawn([threadOn("t1", "Old", betweenHunksOnTheNewSideOnly)]),
			);

			expect(shapes.slice(-2)).toEqual([code, ["t1"]]);
		});

		it("shares its gap with the others there, in line order", () => {
			const shapes = shapesOf(
				drawn([threadOn("t11", "New", 11), threadOn("t9", "New", 9)]),
			);

			expect(shapes.slice(5, 7)).toEqual([["t9", "t11"], "hunk-header"]);
		});

		it("is placed by its last line when its first is shown", () => {
			const shapes = shapesOf(drawn([threadOn("t1", "New", 7, 9)]));

			expect(shapes.slice(4, 7)).toEqual([code, ["t1"], "hunk-header"]);
		});

		it("is left out when the review filter does not match it", () => {
			const model = drawn([{ ...threadOn("t1", "New", 9), state: "done" }]);

			expect(rowsOf(model, "comment")).toEqual([]);
		});

		it("leaves each hunk's navigation on its header", () => {
			const { rows, hunkNav } = drawn([threadOn("t1", "New", 9)]);

			expect(hunkNav.map(({ rowIndex }) => rows[rowIndex].kind)).toEqual([
				"hunk-header",
				"hunk-header",
			]);
		});

		it("is drawn once, under its line, where a hunk does show it", () => {
			const model = drawn([
				threadOn("new", "New", 6),
				threadOn("old", "Old", 9),
			]);

			expect(shapesOf(model)).toEqual([
				"hunk-header",
				code,
				code,
				code,
				["new"],
				code,
				"hunk-header",
				code,
				["old"],
			]);
		});
	});

	it("is not bounded by a hunk with no line on its side", () => {
		const addedOnly = changedFile([
			hunkWith("@@ -0,0 +1,2 @@", [added("one", 1), added("two", 2)]),
			hunkWith("@@ -10 +12 @@", [unchanged("ten", 10, 12)]),
		]);

		const model = buildInlineRows(
			[addedOnly],
			rowOptions({ content: "hunk", comments: [threadOn("t1", "Old", 3)] }),
		);

		expect(shapesOf(model)).toEqual([
			"hunk-header",
			"line",
			"line",
			["t1"],
			"hunk-header",
			"line",
		]);
	});
});
