import { describe, expect, it } from "vitest";
import { readReviewUpdateSnapshot } from "./saved-review-composer.js";

const LINES = {
	file_path: "a.ts",
	source: "Diff",
	side: "New",
	start_line: 2,
	end_line: 4,
};
const TARGET = {
	context: "normal",
	kind: "commit",
	commitOid: "abc",
	filePath: "a.ts",
};
const CAPTURED = { lines: LINES, cachedExcerpt: "+ line", wholeFile: false };
const SAVED = {
	target: TARGET,
	captured: CAPTURED,
	mode: "diff",
	reviewId: "review-a",
	text: "unfinished",
};

describe(readReviewUpdateSnapshot, () => {
	it("reads back the comment as it was saved", () => {
		expect(readReviewUpdateSnapshot(SAVED)).toEqual(SAVED);
	});

	it("reads a comment on a file of the working tree, in no review yet", () => {
		const target = { ...TARGET, kind: "unstaged", commitOid: null };
		const saved = { ...SAVED, target, reviewId: null };

		expect(readReviewUpdateSnapshot(saved)).toEqual(saved);
	});

	it("reads a comment saved before it said whether it is about the whole file", () => {
		const { wholeFile: _, ...captured } = CAPTURED;

		const read = readReviewUpdateSnapshot({ ...SAVED, captured });

		expect(read?.captured.wholeFile).toBe(false);
	});

	it("reads a comment an older version saved with the comparison it was not in", () => {
		const target = { ...TARGET, compareBaseOid: null };

		expect(readReviewUpdateSnapshot({ ...SAVED, target })).toEqual(SAVED);
	});

	it("reads a comment an older version saved with the commit beside its lines", () => {
		const { lines, ...captured } = CAPTURED;
		const anchor = { commit_oid: "", ...lines };

		const read = readReviewUpdateSnapshot({
			...SAVED,
			captured: { ...captured, anchor },
		});

		expect(read).toEqual(SAVED);
	});

	it("reads nothing when nothing was saved", () => {
		expect(readReviewUpdateSnapshot(null)).toBeNull();
	});

	it.each([
		["lacks most of it", { text: "keep this" }],
		["is a list", [SAVED]],
		["has a mode this version does not know", { ...SAVED, mode: "blame" }],
		["has text that is not text", { ...SAVED, text: 7 }],
		[
			"is about lines of another file",
			{
				...SAVED,
				captured: { ...CAPTURED, lines: { ...LINES, file_path: "b.ts" } },
			},
		],
		[
			"starts at line 0",
			{
				...SAVED,
				captured: { ...CAPTURED, lines: { ...LINES, start_line: 0 } },
			},
		],
		[
			"ends before it starts",
			{
				...SAVED,
				captured: { ...CAPTURED, lines: { ...LINES, end_line: 1 } },
			},
		],
	])("keeps for recovery a snapshot that %s", (_, saved) => {
		expect(() => readReviewUpdateSnapshot(saved)).toThrow(
			"The saved comment snapshot is invalid; it has been retained for recovery.",
		);
	});

	it("keeps for recovery a comment on a commit it does not name", () => {
		const target = { ...TARGET, commitOid: null };

		expect(() => readReviewUpdateSnapshot({ ...SAVED, target })).toThrow(
			"The saved comment target cannot be restored; it has been retained for recovery.",
		);
	});
});
