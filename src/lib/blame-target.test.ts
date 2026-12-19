import { describe, expect, it } from "vitest";
import { creditSource, inlineSide } from "./blame-target.js";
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
