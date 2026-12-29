import { describe, expect, it } from "vitest";

import { makeFile } from "../../__tests__/helpers/factories.js";
import {
	backoffDiff,
	backoffLine,
} from "../../__tests__/helpers/files/backoff-diff.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { renamedFrom } from "../../__tests__/helpers/shown-changed-files.js";
import { pathKey } from "./file-status.js";
import {
	creditedLine,
	inlineSide,
	selectedLines,
	shownFileOf,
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
const CURRENT_FILE = {
	before: { type: "workingTree" },
	after: { type: "workingTree" },
} as const;

describe(creditedLine, () => {
	it("credits an added line in the commit shown, at its new path and line", () => {
		const added = backoffLine("Add", null, 12);

		expect(
			creditedLine(COMMIT_DIFF, backoffDiff(), added, inlineSide(added)),
		).toEqual({
			rev: COMMIT_DIFF.after,
			path: "src/backoff.ts",
			shownId: null,
			line: 12,
		});
	});

	it("credits a removed line in the version before, at the path it had there", () => {
		const removed = backoffLine("Delete", 9, null);
		const renamed = backoffDiff({
			status: "Renamed",
			old_path: "src/retry.ts",
		});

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
		const removed = backoffLine("Delete", 9, null);

		expect(
			creditedLine(COMMIT_DIFF, backoffDiff(), removed, inlineSide(removed)),
		).toMatchObject({ path: "src/backoff.ts", line: 9 });
	});

	it("credits an unchanged line in the unified layout after the change", () => {
		const unchanged = backoffLine("Context", 4, 5);

		expect(
			creditedLine(
				COMMIT_DIFF,
				backoffDiff(),
				unchanged,
				inlineSide(unchanged),
			),
		).toMatchObject({ rev: COMMIT_DIFF.after, line: 5 });
	});

	it("credits an unchanged line on the old half of a split before the change", () => {
		const unchanged = backoffLine("Context", 4, 5);
		const renamed = backoffDiff({
			status: "Renamed",
			old_path: "src/retry.ts",
		});

		expect(creditedLine(COMMIT_DIFF, renamed, unchanged, "old")).toMatchObject({
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			line: 4,
		});
	});

	it("names the id of the version the diff drew on the line's side", () => {
		const unchanged = backoffLine("Context", 4, 5);
		const drawn = backoffDiff({
			old_id: anObjectId("01d0"),
			new_id: anObjectId("2e30"),
		});

		expect([
			creditedLine(COMMIT_DIFF, drawn, unchanged, "old")?.shownId,
			creditedLine(COMMIT_DIFF, drawn, unchanged, "new")?.shownId,
		]).toEqual(["01d0", "2e30"]);
	});

	it("keys a path git holds as bytes by those bytes", () => {
		const added = backoffLine("Add", null, 1);
		const bytes = [0x63, 0x61, 0x66, 0xe9];

		expect(
			creditedLine(
				COMMIT_DIFF,
				backoffDiff({ path: "caf\\351", path_bytes: bytes }),
				added,
				"new",
			),
		).toMatchObject({ path: pathKey("caf\\351", bytes), line: 1 });
	});

	it("keys the old path of a renamed file by its bytes where git holds it as bytes", () => {
		const removed = backoffLine("Delete", 2, null);
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const renamed = backoffDiff({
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
		const added = backoffLine("Add", null, 3);

		expect(creditedLine(UNSTAGED, backoffDiff(), added, "new")).toMatchObject({
			rev: { type: "workingTree" },
			line: 3,
		});
	});

	it("credits a line of a file shown whole as the working tree shows it", () => {
		const shown = backoffLine("Context", 4, 4);

		expect(
			creditedLine(CURRENT_FILE, backoffDiff(), shown, "new"),
		).toMatchObject({
			rev: { type: "workingTree" },
			line: 4,
		});
	});

	it("credits a line of the index as the index shows it", () => {
		const added = backoffLine("Add", null, 3);

		expect(creditedLine(STAGED, backoffDiff(), added, "new")).toMatchObject({
			rev: { type: "index" },
			line: 3,
		});
	});

	it("credits nothing before a root commit", () => {
		const removed = backoffLine("Delete", 1, null);
		const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

		expect(creditedLine(rootDiff, backoffDiff(), removed, "old")).toBeNull();
	});

	it("credits nothing for a marker that is no line of the file", () => {
		const marker = backoffLine("NoNewline", null, null);

		expect(creditedLine(COMMIT_DIFF, backoffDiff(), marker, "new")).toBeNull();
	});
});

describe(selectedLines, () => {
	it("names the lines selected after the change where any is there", () => {
		const selected = [
			backoffLine("Delete", 4, null),
			backoffLine("Add", null, 4),
			backoffLine("Context", 5, 5),
		];
		const drawn = backoffDiff({
			old_id: anObjectId("01d0"),
			new_id: anObjectId("2e30"),
		});

		expect(
			selectedLines(COMMIT_DIFF, drawn, selected, { ignoreWhitespace: true }),
		).toEqual({
			side: COMMIT_DIFF.after,
			path: "src/backoff.ts",
			lines: { first: 4, last: 5 },
			shownId: "2e30",
			ignoreWhitespace: true,
		});
	});

	it("names the lines selected before the change where only removed lines are selected", () => {
		const selected = [
			backoffLine("Delete", 7, null),
			backoffLine("Delete", 8, null),
		];
		const renamed = backoffDiff({
			status: "Renamed",
			old_path: "src/retry.ts",
			old_id: anObjectId("01d0"),
		});

		expect(
			selectedLines(COMMIT_DIFF, renamed, selected, {
				ignoreWhitespace: false,
			}),
		).toEqual({
			side: COMMIT_DIFF.before,
			path: "src/retry.ts",
			lines: { first: 7, last: 8 },
			shownId: "01d0",
			ignoreWhitespace: false,
		});
	});

	it("names nothing on a side that shows no file", () => {
		const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;
		const selected = [backoffLine("Delete", 1, null)];

		expect(
			selectedLines(rootDiff, backoffDiff(), selected, {
				ignoreWhitespace: false,
			}),
		).toBeNull();
	});

	it("names nothing where no line selected is a line of the file", () => {
		const selected = [backoffLine("NoNewline", null, null)];

		expect(
			selectedLines(COMMIT_DIFF, backoffDiff(), selected, {
				ignoreWhitespace: false,
			}),
		).toBeNull();
	});
});

describe(shownFileOf, () => {
	const deleted = makeFile("src/backoff.ts", "Deleted");

	it("names the file the version after the change holds", () => {
		const renamed = renamedFrom("src/retry.ts", "src/backoff.ts");

		expect(shownFileOf(UNSTAGED, renamed, { ofCommit: false })).toEqual({
			side: { type: "workingTree" },
			path: "src/backoff.ts",
		});
	});

	it("names a deleted file on the version before the change, the one that holds it", () => {
		expect(shownFileOf(COMMIT_DIFF, deleted, { ofCommit: false })).toEqual({
			side: COMMIT_DIFF.before,
			path: "src/backoff.ts",
		});
	});

	it("names a file a commit deleted on the commit itself, which its history lists", () => {
		expect(shownFileOf(COMMIT_DIFF, deleted, { ofCommit: true })).toEqual({
			side: COMMIT_DIFF.after,
			path: "src/backoff.ts",
		});
	});

	it("names no file where the version holding it is unknown", () => {
		const unknownAfter = { ...COMMIT_DIFF, after: { type: "empty" } } as const;
		const unknownBefore = {
			...COMMIT_DIFF,
			before: { type: "empty" },
		} as const;

		expect(
			shownFileOf(unknownAfter, makeFile("src/backoff.ts"), {
				ofCommit: false,
			}),
		).toBeNull();
		expect(
			shownFileOf(unknownBefore, deleted, {
				ofCommit: false,
			}),
		).toBeNull();
	});
});
