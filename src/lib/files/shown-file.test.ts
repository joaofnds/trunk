import { describe, expect, it } from "vitest";
import type { DiffLine, FileDiff } from "../command-replies.js";
import { pathKey } from "./file-status.js";
import {
	creditedLine,
	inlineSide,
	selectedLines,
	shownFileOf,
	shownLinesOf,
} from "./shown-file.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const COMMIT_DIFF = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
} as const;
const STAGED = {
	before: { type: "head" },
	after: { type: "index" },
} as const;
const UNSTAGED = {
	before: { type: "index" },
	after: { type: "workingTree" },
} as const;
/** A file shown whole, as the working tree holds it. */
const CURRENT_FILE = {
	before: { type: "workingTree" },
	after: { type: "workingTree" },
} as const;

function file(overrides: Partial<FileDiff> = {}): FileDiff {
	return {
		path: "src/backoff.ts",
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
		...overrides,
	};
}

function line(
	origin: DiffLine["origin"],
	old_lineno: number | null,
	new_lineno: number | null,
): DiffLine {
	return {
		origin,
		content: "retry(2500)",
		old_lineno,
		new_lineno,
		spans: [],
		pairing: { kind: "unknown" },
	};
}

describe("creditedLine", () => {
	it("credits an added line in the commit shown, at its new path and line", () => {
		const added = line("Add", null, 12);

		expect(creditedLine(COMMIT_DIFF, file(), added, inlineSide(added))).toEqual(
			{
				rev: COMMIT_DIFF.after,
				path: "src/backoff.ts",
				shownId: null,
				line: 12,
			},
		);
	});

	it("credits a removed line in the version before, at the path it had there", () => {
		const removed = line("Delete", 9, null);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(
			creditedLine(COMMIT_DIFF, renamed, removed, inlineSide(removed)),
		).toEqual({
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			shownId: null,
			line: 9,
		});
	});

	it("credits a removed line of a file that kept its name at that name", () => {
		const removed = line("Delete", 9, null);

		expect(
			creditedLine(COMMIT_DIFF, file(), removed, inlineSide(removed)),
		).toMatchObject({ path: "src/backoff.ts", line: 9 });
	});

	it("credits an unchanged line in the unified layout after the change", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			creditedLine(COMMIT_DIFF, file(), unchanged, inlineSide(unchanged)),
		).toMatchObject({ rev: COMMIT_DIFF.after, line: 5 });
	});

	it("credits an unchanged line on the old half of a split before the change", () => {
		const unchanged = line("Context", 4, 5);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(creditedLine(COMMIT_DIFF, renamed, unchanged, "old")).toMatchObject({
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			line: 4,
		});
	});

	it("names the id of the version the diff drew on the line's side", () => {
		const unchanged = line("Context", 4, 5);
		const drawn = file({ old_id: "01d0", new_id: "2e30" });

		expect([
			creditedLine(COMMIT_DIFF, drawn, unchanged, "old")?.shownId,
			creditedLine(COMMIT_DIFF, drawn, unchanged, "new")?.shownId,
		]).toEqual(["01d0", "2e30"]);
	});

	it("keys a path git holds as bytes by those bytes", () => {
		const added = line("Add", null, 1);
		const bytes = [0x63, 0x61, 0x66, 0xe9];

		expect(
			creditedLine(
				COMMIT_DIFF,
				file({ path: "caf\\351", path_bytes: bytes }),
				added,
				"new",
			),
		).toMatchObject({ path: pathKey("caf\\351", bytes), line: 1 });
	});

	it("keys the old path of a renamed file by its bytes where git holds it as bytes", () => {
		const removed = line("Delete", 2, null);
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const renamed = file({
			status: "Renamed",
			old_path: "caf\\351",
			old_path_bytes: bytes,
		});

		expect(creditedLine(COMMIT_DIFF, renamed, removed, "old")).toMatchObject({
			path: pathKey("caf\\351", bytes),
			line: 2,
		});
	});

	it("credits a line of the working tree as the working tree shows it", () => {
		const added = line("Add", null, 3);

		expect(creditedLine(UNSTAGED, file(), added, "new")).toMatchObject({
			rev: { type: "workingTree" },
			line: 3,
		});
	});

	it("credits a line of a file shown whole as the working tree shows it", () => {
		const shown = line("Context", 4, 4);

		expect(creditedLine(CURRENT_FILE, file(), shown, "new")).toMatchObject({
			rev: { type: "workingTree" },
			line: 4,
		});
	});

	it("credits a line of the index as the index shows it", () => {
		const added = line("Add", null, 3);

		expect(creditedLine(STAGED, file(), added, "new")).toMatchObject({
			rev: { type: "index" },
			line: 3,
		});
	});

	it("credits nothing before a root commit", () => {
		const removed = line("Delete", 1, null);
		const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

		expect(creditedLine(rootDiff, file(), removed, "old")).toBeNull();
	});

	it("credits nothing for a marker that is no line of the file", () => {
		const marker = line("NoNewline", null, null);

		expect(creditedLine(COMMIT_DIFF, file(), marker, "new")).toBeNull();
	});
});

describe("shownLinesOf", () => {
	it("names lines of the version after the change by the file's path and the id the diff drew", () => {
		const drawn = file({ old_id: "01d0", new_id: "2e30" });

		expect(
			shownLinesOf(COMMIT_DIFF, drawn, "new", { first: 3, last: 5 }, true),
		).toEqual({
			side: COMMIT_DIFF.after,
			path: "src/backoff.ts",
			lines: { first: 3, last: 5 },
			shownId: "2e30",
			ignoreWhitespace: true,
		});
	});

	it("names lines of the version before the change by the path the file had there", () => {
		const renamed = file({
			status: "Renamed",
			old_path: "src/retry.ts",
			old_id: "01d0",
		});

		expect(
			shownLinesOf(COMMIT_DIFF, renamed, "old", { first: 2, last: 2 }, false),
		).toEqual({
			side: COMMIT_DIFF.before,
			path: "src/retry.ts",
			lines: { first: 2, last: 2 },
			shownId: "01d0",
			ignoreWhitespace: false,
		});
	});

	it("names nothing on a side that shows no file", () => {
		const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

		expect(
			shownLinesOf(rootDiff, file(), "old", { first: 1, last: 1 }, false),
		).toBeNull();
	});
});

describe("selectedLines", () => {
	it("names the lines selected after the change where any is there", () => {
		const selected = [
			line("Delete", 4, null),
			line("Add", null, 4),
			line("Context", 5, 5),
		];

		expect(selectedLines(COMMIT_DIFF, file(), selected, false)).toMatchObject({
			side: COMMIT_DIFF.after,
			lines: { first: 4, last: 5 },
		});
	});

	it("names the lines selected before the change where only removed lines are selected", () => {
		const selected = [line("Delete", 7, null), line("Delete", 8, null)];

		expect(selectedLines(COMMIT_DIFF, file(), selected, false)).toMatchObject({
			side: COMMIT_DIFF.before,
			lines: { first: 7, last: 8 },
		});
	});

	it("names nothing where no line selected is a line of the file", () => {
		const selected = [line("NoNewline", null, null)];

		expect(selectedLines(COMMIT_DIFF, file(), selected, false)).toBeNull();
	});
});

describe("shownFileOf", () => {
	it("names the file the version after the change holds", () => {
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(shownFileOf(UNSTAGED, renamed, { ofCommit: false })).toEqual({
			side: { type: "workingTree" },
			path: "src/backoff.ts",
		});
	});

	it("names a deleted file on the version before the change, the one that holds it", () => {
		expect(
			shownFileOf(COMMIT_DIFF, file({ status: "Deleted" }), {
				ofCommit: false,
			}),
		).toEqual({
			side: COMMIT_DIFF.before,
			path: "src/backoff.ts",
		});
	});

	it("names a file a commit deleted on the commit itself, which its history lists", () => {
		const deleted = file({ status: "Deleted" });

		expect(shownFileOf(COMMIT_DIFF, deleted, { ofCommit: true })).toEqual({
			side: COMMIT_DIFF.after,
			path: "src/backoff.ts",
		});
	});

	it("names a file a list holds by its status there", () => {
		const listed = {
			path: "src/backoff.ts",
			old_path: null,
			status: "Deleted",
		} as const;

		expect(shownFileOf(STAGED, listed, { ofCommit: false })).toEqual({
			side: STAGED.before,
			path: "src/backoff.ts",
		});
	});

	it("names no file where the version holding it is unknown", () => {
		const unknownAfter = { ...COMMIT_DIFF, after: { type: "empty" } } as const;
		const unknownBefore = {
			...COMMIT_DIFF,
			before: { type: "empty" },
		} as const;

		expect(shownFileOf(unknownAfter, file(), { ofCommit: false })).toBeNull();
		expect(
			shownFileOf(unknownBefore, file({ status: "Deleted" }), {
				ofCommit: false,
			}),
		).toBeNull();
	});
});
