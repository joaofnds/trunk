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
	buildFullFileAnchor,
	fileSelectableIndices,
	gapLength,
} from "./full-file-anchor.js";

const OID = "abc123";

describe("buildFullFileAnchor", () => {
	it("V1: yields a FullFile/New anchor with start/end = min/max new_lineno for a contiguous span", () => {
		const lines = [
			unchanged("ctx", 40),
			added("first", 41),
			added("second", 42),
		];
		const f = fileOfLines(lines, { path: "src/a.ts" });

		const { anchor } = buildFullFileAnchor(OID, f, new Set([1, 2]));

		expect(anchor.source).toBe("FullFile");
		expect(anchor.side).toBe("New");
		expect(anchor.start_line).toBe(41);
		expect(anchor.end_line).toBe(42);
		expect(anchor.commit_oid).toBe(OID);
		expect(anchor.file_path).toBe("src/a.ts");
	});

	it("V1: a single-line selection yields start_line === end_line === that line's new_lineno", () => {
		const lines = [unchanged("only", 7)];
		const f = fileOfLines(lines, { path: "src/single.ts" });

		const { anchor } = buildFullFileAnchor(OID, f, new Set([0]));

		expect(anchor.start_line).toBe(7);
		expect(anchor.end_line).toBe(7);
	});

	it("V2: a span passing over a Delete line excludes it from BOTH the range and the excerpt", () => {
		// The Delete line's old_lineno (99) sits outside the new-side range; a buggy
		// impl folding it in would widen the range to 41..99.
		const lines = [
			added("kept-a", 41),
			removed("gone", 99),
			added("kept-b", 42),
		];
		const f = fileOfLines(lines, { path: "src/b.ts" });

		const { anchor, cachedExcerpt } = buildFullFileAnchor(
			OID,
			f,
			new Set([0, 1, 2]),
		);

		expect(anchor.start_line).toBe(41);
		expect(anchor.end_line).toBe(42);
		expect(cachedExcerpt).toBe("kept-a\nkept-b");
		expect(cachedExcerpt).not.toContain("gone");
	});

	it("V3: cachedExcerpt is plain new-side content joined by newline, with no +/-/space prefix", () => {
		const lines = [
			added("const x = 1;", 10),
			added("const y = 2;", 11),
			added("return x + y;", 12),
		];
		const f = fileOfLines(lines, { path: "src/c.ts" });

		const { cachedExcerpt } = buildFullFileAnchor(OID, f, new Set([0, 1, 2]));

		expect(cachedExcerpt).toBe("const x = 1;\nconst y = 2;\nreturn x + y;");
		expect(cachedExcerpt.startsWith("+")).toBe(false);
		expect(cachedExcerpt.startsWith(" ")).toBe(false);
	});

	it("V4: a gap-crossing span keeps a correct blob range and inserts a '… N lines unchanged …' marker", () => {
		// new_lineno jumps 5 -> 50 across the span (a dropped-hunk boundary). The
		// range still spans the gap (blob coords are monotonic) and the excerpt
		// inserts a single marker with N = 50 - 5 - 1 = 44.
		const lines = [unchanged("before-gap", 5), unchanged("after-gap", 50)];
		const f = fileOfLines(lines, { path: "src/d.ts" });

		const { anchor, cachedExcerpt } = buildFullFileAnchor(
			OID,
			f,
			new Set([0, 1]),
		);

		expect(anchor.start_line).toBe(5);
		expect(anchor.end_line).toBe(50);
		expect(cachedExcerpt).toBe("before-gap\n… 44 lines unchanged …\nafter-gap");
	});

	it("drops the newline libgit2 leaves on each line, keeping an empty line", () => {
		const lines = [added("first\n", 10), added("\n", 11), added("last", 12)];
		const f = fileOfLines(lines, { path: "src/e.ts" });

		const { cachedExcerpt } = buildFullFileAnchor(OID, f, new Set([0, 1, 2]));

		expect(cachedExcerpt).toBe("first\n\nlast");
	});

	it("writes a gap marker that reads back as the lines it skipped", () => {
		const lines = [unchanged("before", 5), unchanged("after", 50)];
		const f = fileOfLines(lines, { path: "src/d.ts" });

		const { cachedExcerpt } = buildFullFileAnchor(OID, f, new Set([0, 1]));

		expect(cachedExcerpt.split("\n").map(gapLength)).toEqual([null, 44, null]);
	});
});

describe("fileSelectableIndices", () => {
	it("returns the flat indices of every new-side line, excluding Delete lines", () => {
		const lines = [
			unchanged("ctx", 40),
			removed("gone", 99),
			added("added", 41),
		];
		const f = fileOfLines(lines, { path: "src/a.ts" });

		expect(fileSelectableIndices(f)).toEqual(new Set([0, 2]));
	});

	it("indices are continuous across multiple hunks (flat over hunks.flatMap)", () => {
		const f: FileDiff = changedFile(
			[
				hunkOfLines([added("h1-a", 1), removed("h1-del", 2)]),
				hunkOfLines([added("h2-a", 50), added("h2-b", 51)]),
			],
			"src/multi.ts",
		);

		// Flat list: [add, delete, add, add] -> new-side at flat indices 0, 2, 3.
		expect(fileSelectableIndices(f)).toEqual(new Set([0, 2, 3]));
	});

	it("is empty for a pure-deletion file (no new side)", () => {
		const lines = [removed("gone-a", 1), removed("gone-b", 2)];
		const f = fileOfLines(lines, { path: "src/dead.ts", status: "Deleted" });

		expect(fileSelectableIndices(f)).toEqual(new Set());
	});
});
