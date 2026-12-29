import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	fileOfLines,
	hunkOfLines,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import type { FileDiff } from "../command-replies.js";
import {
	captureFullFileLines,
	fileSelectableIndices,
	gapLength,
} from "./full-file-anchor.js";

describe(captureFullFileLines, () => {
	it("anchors a selection to the new side, from its first line to its last", () => {
		const lines = [
			unchanged("ctx", 40),
			added("first", 41),
			added("second", 42),
		];
		const file = fileOfLines(lines, { path: "src/a.ts" });

		const { lines: taken } = captureFullFileLines(file, new Set([1, 2]));

		expect(taken.source).toBe("FullFile");
		expect(taken.side).toBe("New");
		expect(taken.start_line).toBe(41);
		expect(taken.end_line).toBe(42);
		expect(taken.file_path).toBe("src/a.ts");
	});

	it("starts and ends a one-line selection on that line", () => {
		const lines = [unchanged("only", 7)];
		const file = fileOfLines(lines, { path: "src/single.ts" });

		const { lines: taken } = captureFullFileLines(file, new Set([0]));

		expect(taken.start_line).toBe(7);
		expect(taken.end_line).toBe(7);
	});

	it("leaves a deleted line out of the range and the excerpt", () => {
		const lines = [
			added("kept-a", 41),
			removed("gone", 99),
			added("kept-b", 42),
		];
		const file = fileOfLines(lines, { path: "src/b.ts" });

		const { lines: taken, cachedExcerpt } = captureFullFileLines(
			file,
			new Set([0, 1, 2]),
		);

		expect(taken.start_line).toBe(41);
		expect(taken.end_line).toBe(42);
		expect(cachedExcerpt).toBe("kept-a\nkept-b");
	});

	it("quotes the lines without diff markers", () => {
		const lines = [
			added("const x = 1;", 10),
			added("const y = 2;", 11),
			added("return x + y;", 12),
		];
		const file = fileOfLines(lines, { path: "src/c.ts" });

		const { cachedExcerpt } = captureFullFileLines(file, new Set([0, 1, 2]));

		expect(cachedExcerpt).toBe("const x = 1;\nconst y = 2;\nreturn x + y;");
	});

	it("marks the lines a selection skips across a gap", () => {
		const lines = [unchanged("before-gap", 5), unchanged("after-gap", 50)];
		const file = fileOfLines(lines, { path: "src/d.ts" });

		const { lines: taken, cachedExcerpt } = captureFullFileLines(
			file,
			new Set([0, 1]),
		);

		expect(taken.start_line).toBe(5);
		expect(taken.end_line).toBe(50);
		expect(cachedExcerpt).toBe("before-gap\n… 44 lines unchanged …\nafter-gap");
	});

	it("drops the newline libgit2 leaves on each line, keeping an empty line", () => {
		const lines = [added("first\n", 10), added("\n", 11), added("last", 12)];
		const file = fileOfLines(lines, { path: "src/e.ts" });

		const { cachedExcerpt } = captureFullFileLines(file, new Set([0, 1, 2]));

		expect(cachedExcerpt).toBe("first\n\nlast");
	});

	it("writes a gap marker that reads back as the lines it skipped", () => {
		const lines = [unchanged("before", 5), unchanged("after", 50)];
		const file = fileOfLines(lines, { path: "src/d.ts" });

		const { cachedExcerpt } = captureFullFileLines(file, new Set([0, 1]));

		expect(cachedExcerpt.split("\n").map(gapLength)).toEqual([null, 44, null]);
	});
});

describe(fileSelectableIndices, () => {
	it("returns the flat indices of every new-side line, excluding Delete lines", () => {
		const lines = [
			unchanged("ctx", 40),
			removed("gone", 99),
			added("added", 41),
		];
		const file = fileOfLines(lines, { path: "src/a.ts" });

		expect(fileSelectableIndices(file)).toEqual(new Set([0, 2]));
	});

	it("indices are continuous across multiple hunks (flat over hunks.flatMap)", () => {
		const file: FileDiff = changedFile(
			[
				hunkOfLines([added("h1-a", 1), removed("h1-del", 2)]),
				hunkOfLines([added("h2-a", 50), added("h2-b", 51)]),
			],
			"src/multi.ts",
		);

		expect(fileSelectableIndices(file)).toEqual(new Set([0, 2, 3]));
	});

	it("is empty for a pure-deletion file (no new side)", () => {
		const lines = [removed("gone-a", 1), removed("gone-b", 2)];
		const file = fileOfLines(lines, { path: "src/dead.ts", status: "Deleted" });

		expect(fileSelectableIndices(file)).toEqual(new Set());
	});
});
