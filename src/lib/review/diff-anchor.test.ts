import { describe, expect, it } from "vitest";
import {
	added,
	fileOfLines,
	hunkOfLines,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { captureDiffLines, hunkSelectableIndices } from "./diff-anchor.js";

describe(captureDiffLines, () => {
	it("resolves a pure-Add selection on a Modified file to the New side over new_lineno", () => {
		const lines = [
			unchanged("ctx", 40),
			added("first", 41),
			added("second", 42),
		];
		const f = fileOfLines(lines, { path: "src/a.ts" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([1, 2]));

		expect(taken.side).toBe("New");
		expect(taken.start_line).toBe(41);
		expect(taken.end_line).toBe(42);
	});

	it("resolves a pure-Delete selection to the Old side over old_lineno", () => {
		const lines = [
			unchanged("ctx", 15),
			removed("gone-one", 16),
			removed("gone-two", 17),
		];
		const f = fileOfLines(lines, { path: "src/b.ts" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([1, 2]));

		expect(taken.side).toBe("Old");
		expect(taken.start_line).toBe(16);
		expect(taken.end_line).toBe(17);
	});

	it("anchors a range of unchanged lines alone to the New side over new_lineno", () => {
		const lines = [
			unchanged("ctx-one", 7, 9),
			unchanged("ctx-two", 8, 10),
			added("added", 11),
		];
		const f = fileOfLines(lines, { path: "src/c.ts" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([0, 1]));

		expect(taken.side).toBe("New");
		expect(taken.start_line).toBe(9);
		expect(taken.end_line).toBe(10);
	});

	it("anchors removed lines with the unchanged line after them to the Old side over old_lineno", () => {
		const lines = [
			removed("gone", 16),
			unchanged("ctx", 17, 15),
			added("added", 16),
		];
		const f = fileOfLines(lines, { path: "src/d.ts" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([0, 1]));

		expect(taken.side).toBe("Old");
		expect(taken.start_line).toBe(16);
		expect(taken.end_line).toBe(17);
	});

	it("resolves a mixed Add+Delete selection to New, drops Delete linenos from the range, keeps them in the excerpt", () => {
		// Delete's old_lineno (99) sits OUTSIDE the Add range so a buggy impl that
		// folded it in (e.g. new_lineno ?? old_lineno) would widen the range to 16..99.
		const lines = [
			removed("old-line", 99),
			added("new-line-a", 16),
			added("new-line-b", 17),
		];
		const f = fileOfLines(lines, { path: "src/c.ts" });

		const { lines: taken, cachedExcerpt } = captureDiffLines(
			f,
			0,
			new Set([0, 1, 2]),
		);

		expect(taken.side).toBe("New");
		// Range is min..max of the Add lines' new_lineno only — the Delete's old_lineno (99)
		// must not widen the range; 16..17 comes from the Add lines alone.
		expect(taken.start_line).toBe(16);
		expect(taken.end_line).toBe(17);
		// Excerpt still carries the dropped `-` line.
		expect(cachedExcerpt).toContain("-old-line");
		expect(cachedExcerpt).toContain("+new-line-a");
	});

	it("collapses a non-contiguous selection to min..max of the chosen side without rejection", () => {
		const lines = [
			added("ten", 10),
			unchanged("eleven-ctx", 11),
			added("twelve", 12),
			unchanged("thirteen-ctx", 13),
			added("fourteen", 14),
		];
		const f = fileOfLines(lines, { path: "src/d.ts" });

		// Gap: select indices 0 and 4 only.
		const { lines: taken, cachedExcerpt } = captureDiffLines(
			f,
			0,
			new Set([0, 4]),
		);

		expect(taken.side).toBe("New");
		expect(taken.start_line).toBe(10);
		expect(taken.end_line).toBe(14);
		// Excerpt spans the contiguous index range 0..4, so in-between context appears.
		expect(cachedExcerpt).toContain(" eleven-ctx");
		expect(cachedExcerpt).toContain(" thirteen-ctx");
	});

	it("forces side New for a new file regardless of selected origins", () => {
		const lines = [added("brand-new", 1)];
		const f = fileOfLines(lines, { path: "src/new.ts", status: "New" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([0]));

		expect(taken.side).toBe("New");
		expect(taken.start_line).toBe(1);
		expect(taken.end_line).toBe(1);
	});

	it("forces side Old for a Deleted file", () => {
		const lines = [removed("removed-one", 1), removed("removed-two", 2)];
		const f = fileOfLines(lines, { path: "src/old.ts", status: "Deleted" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([0, 1]));

		expect(taken.side).toBe("Old");
		expect(taken.start_line).toBe(1);
		expect(taken.end_line).toBe(2);
	});

	it("forces side New and stores the new path for a Renamed file", () => {
		const lines = [added("renamed-content", 5)];
		const f = fileOfLines(lines, {
			path: "src/renamed-new-path.ts",
			status: "Renamed",
		});

		const { lines: taken } = captureDiffLines(f, 0, new Set([0]));

		expect(taken.side).toBe("New");
		expect(taken.file_path).toBe("src/renamed-new-path.ts");
	});

	it("takes the side of a file shown whole from the selected lines", () => {
		const lines = [added("add", 9)];
		const f = fileOfLines(lines, { path: "src/whole.ts", status: null });

		const { lines: taken } = captureDiffLines(f, 0, new Set([0]));

		expect(taken.side).toBe("New");
	});

	it("assembles cachedExcerpt as origin-prefixed diff-format lines over the contiguous index span", () => {
		const lines = [
			unchanged("before", 40),
			removed("removed", 41),
			added("added", 41),
			unchanged("after", 42),
		];
		const f = fileOfLines(lines, { path: "src/e.ts" });

		const { cachedExcerpt } = captureDiffLines(f, 0, new Set([1, 2]));

		// Selection is indices 1..2, so the contiguous span is exactly those two lines.
		expect(cachedExcerpt).toBe("-removed\n+added");
	});

	it("separates excerpt lines by one newline when each line carries its own", () => {
		// libgit2 hands every diff line over with its terminating newline.
		const lines = [removed("removed\n", 41), added("added\n", 41)];
		const f = fileOfLines(lines, { path: "src/e.ts" });

		const { cachedExcerpt } = captureDiffLines(f, 0, new Set([0, 1]));

		expect(cachedExcerpt).toBe("-removed\n+added");
	});

	it("takes the lines as a diff shows them", () => {
		const lines = [added("x", 1)];
		const f = fileOfLines(lines, { path: "src/f.ts" });

		const { lines: taken } = captureDiffLines(f, 0, new Set([0]));

		expect(taken).toEqual({
			file_path: "src/f.ts",
			source: "Diff",
			side: "New",
			start_line: 1,
			end_line: 1,
		});
	});
});

describe("hunkSelectableIndices", () => {
	it("returns only the non-context indices of a mixed Add/Delete/Context hunk", () => {
		const h = hunkOfLines([
			unchanged("ctx", 40),
			removed("gone", 41),
			added("new", 41),
			unchanged("ctx", 42),
		]);

		expect(hunkSelectableIndices(h)).toEqual(new Set([1, 2]));
	});

	it("returns every index of a pure-Add hunk", () => {
		const h = hunkOfLines([added("a", 1), added("b", 2)]);

		expect(hunkSelectableIndices(h)).toEqual(new Set([0, 1]));
	});

	it("returns every index of a pure-Delete hunk", () => {
		const h = hunkOfLines([removed("a", 1), removed("b", 2)]);

		expect(hunkSelectableIndices(h)).toEqual(new Set([0, 1]));
	});

	it("returns an empty set for a pure-context hunk", () => {
		const h = hunkOfLines([unchanged("a", 1), unchanged("b", 2)]);

		expect(hunkSelectableIndices(h)).toEqual(new Set());
	});
});
