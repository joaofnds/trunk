import { describe, expect, it } from "vitest";
import { pathKey } from "./file-status.js";
import { creditedLine, inlineSide } from "./shown-file.js";
import type { DiffLine, FileDiff } from "./types.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const COMMIT_DIFF = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
	afterIsLocalWork: false,
} as const;
const STAGED = {
	before: { type: "head" },
	after: { type: "index" },
	afterIsLocalWork: false,
} as const;
const UNSTAGED = {
	before: { type: "index" },
	after: { type: "workingTree" },
	afterIsLocalWork: false,
} as const;
/** A file shown whole, as the working tree holds it. */
const CURRENT_FILE = {
	before: { type: "workingTree" },
	after: { type: "workingTree" },
	afterIsLocalWork: false,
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
