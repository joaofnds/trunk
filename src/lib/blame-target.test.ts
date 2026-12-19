import { describe, expect, it } from "vitest";
import {
	charactersHistoryOf,
	creditSource,
	inlineSide,
	lineHistoryOf,
} from "./blame-target.js";
import type { DiffLine, FileDiff } from "./types.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const COMMIT_DIFF = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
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
	return { origin, content: "retry(2500)", old_lineno, new_lineno, spans: [] };
}

describe("creditSource", () => {
	it("credits an added line in the commit shown, at its new path and line", () => {
		const added = line("Add", null, 12);

		expect(creditSource(COMMIT_DIFF, file(), added, inlineSide(added))).toEqual(
			{
				kind: "blame",
				rev: COMMIT_DIFF.after,
				path: "src/backoff.ts",
				line: 12,
			},
		);
	});

	it("credits a removed line in the version before, at the path it had there", () => {
		const removed = line("Delete", 9, null);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(
			creditSource(COMMIT_DIFF, renamed, removed, inlineSide(removed)),
		).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			line: 9,
		});
	});

	it("credits a removed line of a file that kept its name at that name", () => {
		const removed = line("Delete", 9, null);

		expect(
			creditSource(COMMIT_DIFF, file(), removed, inlineSide(removed)),
		).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: "src/backoff.ts",
			line: 9,
		});
	});

	it("credits an unchanged line in the unified layout after the change", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			creditSource(COMMIT_DIFF, file(), unchanged, inlineSide(unchanged)),
		).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.after,
			path: "src/backoff.ts",
			line: 5,
		});
	});

	it("credits an unchanged line on the old half of a split before the change", () => {
		const unchanged = line("Context", 4, 5);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(creditSource(COMMIT_DIFF, renamed, unchanged, "old")).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			line: 4,
		});
	});

	it("names a path git holds as bytes by those bytes", () => {
		const added = line("Add", null, 1);
		const bytes = [0x63, 0x61, 0x66, 0xe9];

		expect(
			creditSource(
				COMMIT_DIFF,
				file({ path: "caf\\351", path_bytes: bytes }),
				added,
				"new",
			),
		).toEqual({ kind: "blame", rev: COMMIT_DIFF.after, path: bytes, line: 1 });
	});

	it("names the old path of a renamed file by its bytes where git holds it as bytes", () => {
		const removed = line("Delete", 2, null);
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const renamed = file({
			status: "Renamed",
			old_path: "caf\\351",
			old_path_bytes: bytes,
		});

		expect(creditSource(COMMIT_DIFF, renamed, removed, "old")).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: bytes,
			line: 2,
		});
	});

	describe("when the side has no commit to blame", () => {
		it("credits nothing before a root commit", () => {
			const removed = line("Delete", 1, null);
			const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

			expect(creditSource(rootDiff, file(), removed, "old")).toBeNull();
		});

		it("credits nothing in a file shown as the working tree holds it", () => {
			const unchanged = line("Context", 4, 4);
			const currentFile = {
				before: { type: "workingTree" },
				after: { type: "workingTree" },
			} as const;

			expect(creditSource(currentFile, file(), unchanged, "new")).toBeNull();
		});
	});

	describe("in the staged diff", () => {
		const STAGED = {
			before: { type: "head" },
			after: { type: "index" },
		} as const;

		it("credits a removed line in the version HEAD names", () => {
			const removed = line("Delete", 9, null);

			expect(creditSource(STAGED, file(), removed, "old")).toEqual({
				kind: "blame",
				rev: { type: "head" },
				path: "src/backoff.ts",
				line: 9,
			});
		});

		it("credits an added line in the index", () => {
			const added = line("Add", null, 12);

			expect(creditSource(STAGED, file(), added, "new")).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 12,
			});
		});
	});

	describe("in the unstaged diff", () => {
		const UNSTAGED = {
			before: { type: "index" },
			after: { type: "workingTree" },
		} as const;

		it("credits a removed line in the index", () => {
			const removed = line("Delete", 9, null);

			expect(creditSource(UNSTAGED, file(), removed, "old")).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 9,
			});
		});

		it("reads an added line as unstaged, since only the working tree holds it", () => {
			const added = line("Add", null, 3);

			expect(creditSource(UNSTAGED, file(), added, "new")).toEqual({
				kind: "unstaged",
				line: 3,
			});
		});

		it("credits an unchanged line where the index holds it", () => {
			const unchanged = line("Context", 4, 6);

			expect(creditSource(UNSTAGED, file(), unchanged, "new")).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 4,
			});
		});
	});

	it("credits nothing on the marker for a missing final newline", () => {
		const marker = line("NoNewline", null, null);

		expect(creditSource(COMMIT_DIFF, file(), marker, "new")).toBeNull();
	});
});

describe("lineHistoryOf", () => {
	it("follows added and unchanged lines from the commit shown, at their new numbers", () => {
		const selected = [line("Context", 11, 12), line("Add", null, 13)];

		expect(lineHistoryOf(COMMIT_DIFF, file(), selected)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 12, last: 13 },
		});
	});

	it("follows unchanged lines from the commit shown", () => {
		const selected = [line("Context", 11, 12)];

		expect(lineHistoryOf(COMMIT_DIFF, file(), selected)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 12, last: 12 },
		});
	});

	it("follows lines the change removed from the version before, at the path they had there", () => {
		const selected = [line("Delete", 9, null), line("Delete", 10, null)];
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(lineHistoryOf(COMMIT_DIFF, renamed, selected)).toEqual({
			commit: PARENT,
			path: "src/retry.ts",
			lines: { first: 9, last: 10 },
		});
	});

	it("follows the lines a change both removed and added where the change left them", () => {
		const selected = [line("Delete", 9, null), line("Add", null, 9)];

		expect(lineHistoryOf(COMMIT_DIFF, file(), selected)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 9, last: 9 },
		});
	});

	it("names a path git holds as bytes by its key", () => {
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const named = file({ path: "caf\\351", path_bytes: bytes });

		expect(lineHistoryOf(COMMIT_DIFF, named, [line("Add", null, 1)])).toEqual({
			commit: SHOWN,
			path: `caf\\351\0${JSON.stringify(bytes)}`,
			lines: { first: 1, last: 1 },
		});
	});

	it("names the old path of a renamed file by its key where git holds it as bytes", () => {
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const renamed = file({
			status: "Renamed",
			old_path: "caf\\351",
			old_path_bytes: bytes,
		});

		expect(
			lineHistoryOf(COMMIT_DIFF, renamed, [line("Delete", 2, null)]),
		).toEqual({
			commit: PARENT,
			path: `caf\\351\0${JSON.stringify(bytes)}`,
			lines: { first: 2, last: 2 },
		});
	});

	describe("opens no history", () => {
		it("before a root commit", () => {
			const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

			expect(
				lineHistoryOf(rootDiff, file(), [line("Delete", 1, null)]),
			).toBeNull();
		});

		it("in a version no commit holds yet", () => {
			const staged = {
				before: { type: "head" },
				after: { type: "index" },
			} as const;

			expect(lineHistoryOf(staged, file(), [line("Add", null, 3)])).toBeNull();
		});

		it("for a selection that holds no numbered line", () => {
			const marker = line("NoNewline", null, null);

			expect(lineHistoryOf(COMMIT_DIFF, file(), [marker])).toBeNull();
		});
	});
});

describe("charactersHistoryOf", () => {
	const NUMBER = { from: 6, to: 10 };

	it("follows characters of an added line from the commit shown, on the line without its break", () => {
		const added = { ...line("Add", null, 12), content: "retry(2500)\n" };

		expect(
			charactersHistoryOf(COMMIT_DIFF, file(), added, "new", NUMBER),
		).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			characters: { line: 12, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of a removed line from the version before, at the path it had there", () => {
		const removed = line("Delete", 9, null);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(
			charactersHistoryOf(COMMIT_DIFF, renamed, removed, "old", NUMBER),
		).toEqual({
			commit: PARENT,
			path: "src/retry.ts",
			characters: { line: 9, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of an unchanged line on the side they were selected on", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			charactersHistoryOf(COMMIT_DIFF, file(), unchanged, "old", NUMBER),
		).toEqual({
			commit: PARENT,
			path: "src/backoff.ts",
			characters: { line: 4, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	describe("opens no history", () => {
		it("in a version no commit holds yet", () => {
			const staged = {
				before: { type: "head" },
				after: { type: "index" },
			} as const;

			expect(
				charactersHistoryOf(
					staged,
					file(),
					line("Add", null, 3),
					"new",
					NUMBER,
				),
			).toBeNull();
		});

		it("for a line with no number on the side selected", () => {
			const marker = line("NoNewline", null, null);

			expect(
				charactersHistoryOf(COMMIT_DIFF, file(), marker, "new", NUMBER),
			).toBeNull();
		});
	});
});
