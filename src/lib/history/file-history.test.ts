import { beforeEach, describe, expect, it } from "vitest";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import { hunkOf } from "../../__tests__/helpers/hunk-of.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { FileChange } from "../command-replies.js";
import { pathKey } from "../files/file-status.js";
import { changeEvent, GitFileHistories } from "./file-history.js";

const TIP = "c0ffee0000000000000000000000000000000000";
const CHANGED = "5eed000000000000000000000000000000000000";
const LATIN1_NAME = [99, 97, 102, 233, 46, 116, 115];

const EDIT = {
	commit: CHANGED,
	parents: ["decade0000000000000000000000000000000000"],
	summary: "Back off before retrying",
	author_name: "Ana Lima",
	author_email: "ana@example.com",
	author_timestamp: 1_765_000_000,
	committer_name: "Bo Chen",
	committer_email: "bo@example.com",
	committer_timestamp: 1_765_100_000,
	path: "src/retry.ts",
	kind: "edited",
} as const satisfies FileChange;

describe(GitFileHistories, () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("names each change's commit, author, time and the path the file had there", async () => {
		host.seedResponse("file_history", { changes: [EDIT], more: true });

		const page = await new GitFileHistories("/repo").pageOf(
			{ commit: TIP, path: pathKey("src/retry.ts") },
			0,
		);

		expect(page).toEqual({
			changes: [
				{
					commit: CHANGED,
					summary: "Back off before retrying",
					authorName: "Ana Lima",
					authorTime: 1_765_000_000,
					path: "src/retry.ts",
					change: { kind: "edited" },
					lines: null,
				},
			],
			more: true,
		});
	});

	it("asks git for the file's changes from its commit, after the ones already shown", async () => {
		host.seedResponse("file_history", { changes: [EDIT], more: false });

		await new GitFileHistories("/repo").pageOf(
			{ commit: TIP, path: pathKey("src/retry.ts") },
			100,
		);

		expect(host.sent("file_history")).toEqual([
			{
				path: "/repo",
				commit: TIP,
				filePath: "src/retry.ts",
				skip: 100,
			},
		]);
	});

	it("keeps where a renamed file came from and whether its text changed too", async () => {
		host.seedResponse("file_history", {
			changes: [
				{ ...EDIT, kind: "renamed", old_path: "src/backoff.ts", edited: false },
			],
			more: false,
		});

		const page = await new GitFileHistories("/repo").pageOf(
			{ commit: TIP, path: pathKey("src/retry.ts") },
			0,
		);

		expect(page.changes[0]?.change).toEqual({
			kind: "renamed",
			oldPath: pathKey("src/backoff.ts"),
			edited: false,
		});
	});

	describe("when git holds a path as bytes", () => {
		const shown = "caf\\351.ts";

		it("asks for the file by those bytes", async () => {
			host.seedResponse("file_history", { changes: [EDIT], more: false });

			await new GitFileHistories("/repo").pageOf(
				{ commit: TIP, path: pathKey(shown, LATIN1_NAME) },
				0,
			);

			expect(host.sent("file_history")).toMatchObject([
				{ filePath: LATIN1_NAME },
			]);
		});

		it("keys the path each change names by its bytes", async () => {
			host.seedResponse("file_history", {
				changes: [
					{
						...EDIT,
						path: shown,
						path_bytes: LATIN1_NAME,
						kind: "copied",
						old_path: shown,
						old_path_bytes: LATIN1_NAME,
						edited: true,
					},
				],
				more: false,
			});

			const page = await new GitFileHistories("/repo").pageOf(
				{ commit: TIP, path: pathKey("src/retry.ts") },
				0,
			);

			expect(page.changes[0]).toMatchObject({
				path: pathKey(shown, LATIN1_NAME),
				change: {
					kind: "copied",
					oldPath: pathKey(shown, LATIN1_NAME),
					edited: true,
				},
			});
		});
	});

	describe("for a range of the file's lines", () => {
		const LINES = {
			commit: TIP,
			path: pathKey("src/retry.ts"),
			lines: { first: 12, last: 30 },
		};

		it("asks git for the changes to the lines from the file's commit, after the ones already shown", async () => {
			host.seedResponse("line_history", {
				changes: [{ ...EDIT, lines: null }],
				more: false,
			});

			await new GitFileHistories("/repo").pageOf(LINES, 100);

			expect(host.sent("line_history")).toEqual([
				{
					path: "/repo",
					commit: TIP,
					filePath: "src/retry.ts",
					lines: { first: 12, last: 30 },
					skip: 100,
				},
			]);
		});

		it("carries the line that stands for each change to the lines", async () => {
			const lines = { number: 13, text: "const max = 2500;", written: 2 };
			host.seedResponse("line_history", {
				changes: [{ ...EDIT, lines }],
				more: false,
			});

			const page = await new GitFileHistories("/repo").pageOf(LINES, 0);

			expect(page.changes[0]?.lines).toEqual(lines);
		});
	});

	describe("hunksBetween", () => {
		const BASE = "decade0000000000000000000000000000000000";
		const FILE = { commit: CHANGED, path: pathKey("src/backoff.ts") };

		it("asks git for the file's change from the base with no context lines", async () => {
			host.seedResponse("diff_compare_file", null);

			await new GitFileHistories("/repo").hunksBetween(BASE, FILE);

			expect(host.sent("diff_compare_file")).toEqual([
				{
					path: "/repo",
					baseOid: BASE,
					targetOid: CHANGED,
					filePath: "src/backoff.ts",
					options: {
						contextLines: 0,
						ignoreWhitespace: false,
						showFullFile: false,
					},
				},
			]);
		});

		it("returns the hunks of the file's change", async () => {
			const hunk = hunkOf("@@ -3,2 +3,4 @@");
			host.seedResponse("diff_compare_file", changedFile([hunk]));

			const hunks = await new GitFileHistories("/repo").hunksBetween(
				BASE,
				FILE,
			);

			expect(hunks).toEqual([hunk]);
		});

		it("returns none where the file reads the same in both", async () => {
			host.seedResponse("diff_compare_file", null);

			const hunks = await new GitFileHistories("/repo").hunksBetween(
				BASE,
				FILE,
			);

			expect(hunks).toEqual([]);
		});
	});

	describe("press", () => {
		const SHOWN = {
			side: { type: "workingTree" },
			path: pathKey("src/retry.ts"),
			lines: { first: 3, last: 5 },
			shownId: anObjectId("abc0000000000000000000000000000000000000"),
			ignoreWhitespace: true,
		} as const;

		it("asks for the lines of the side shown, as the view drew them", async () => {
			host.seedResponse("history_press", {
				status: "pressed",
				steps: [],
				starts: [],
			});

			await new GitFileHistories("/repo").press(SHOWN);

			expect(host.sent("history_press")).toEqual([
				{
					path: "/repo",
					side: { type: "workingTree" },
					filePath: "src/retry.ts",
					lines: { first: 3, last: 5 },
					ignoreWhitespace: true,
					shownId: "abc0000000000000000000000000000000000000",
				},
			]);
		});

		it("names each uncommitted change it passed and each start below them", async () => {
			host.seedResponse("history_press", {
				status: "pressed",
				steps: [{ change: "unstaged" }],
				starts: [
					{
						commit: TIP,
						path: "src/retry.ts",
						lines: { first: 3, last: 5 },
					},
				],
			});

			const pressed = await new GitFileHistories("/repo").press(SHOWN);

			expect(pressed).toEqual({
				status: "pressed",
				steps: [{ change: "unstaged" }],
				starts: [
					{
						commit: TIP,
						path: "src/retry.ts",
						lines: { first: 3, last: 5 },
					},
				],
			});
		});

		it("keys a start whose path git holds as bytes by those bytes", async () => {
			const lines = { first: 3, last: 5 };
			host.seedResponse("history_press", {
				status: "pressed",
				steps: [],
				starts: [
					{ commit: TIP, path: "caf\\xe9.ts", path_bytes: LATIN1_NAME, lines },
				],
			});

			const pressed = await new GitFileHistories("/repo").press(SHOWN);

			expect(pressed).toMatchObject({
				starts: [{ path: pathKey("caf\\xe9.ts", LATIN1_NAME) }],
			});
		});

		it("says why where no line of the file can be followed", async () => {
			host.seedResponse("history_press", {
				status: "refused",
				reason: "binary",
			});

			const pressed = await new GitFileHistories("/repo").press(SHOWN);

			expect(pressed).toEqual({ status: "refused", reason: "binary" });
		});

		it("sends a path git holds as bytes as those bytes", async () => {
			host.seedResponse("history_press", {
				status: "refused",
				reason: "symlink",
			});

			await new GitFileHistories("/repo").press({
				...SHOWN,
				path: pathKey("caf\\xe9.ts", LATIN1_NAME),
			});

			expect(host.sent("history_press")).toMatchObject([
				{ filePath: LATIN1_NAME },
			]);
		});
	});

	describe("fileStarts", () => {
		const SHOWN = {
			side: { type: "index" },
			path: pathKey("src/retry.ts"),
		} as const;

		it("asks where the history of the file the side shows starts", async () => {
			host.seedResponse("file_history_starts", []);

			await new GitFileHistories("/repo").fileStarts(SHOWN);

			expect(host.sent("file_history_starts")).toEqual([
				{
					path: "/repo",
					side: { type: "index" },
					filePath: "src/retry.ts",
				},
			]);
		});

		it("keys each start's path, as bytes where git holds it as bytes, with the change shown there", async () => {
			host.seedResponse("file_history_starts", [
				{ commit: TIP, path: "src/retry.ts", change: CHANGED },
				{
					commit: CHANGED,
					path: "caf\\xe9.ts",
					path_bytes: LATIN1_NAME,
					change: null,
				},
			]);

			const starts = await new GitFileHistories("/repo").fileStarts(SHOWN);

			expect(starts).toEqual([
				{ commit: TIP, path: "src/retry.ts", change: CHANGED },
				{
					commit: CHANGED,
					path: pathKey("caf\\xe9.ts", LATIN1_NAME),
					change: null,
				},
			]);
		});
	});
});

describe(changeEvent, () => {
	it.each([
		[{ kind: "added" }, "Added"],
		[{ kind: "deleted" }, "Deleted"],
		[{ kind: "mode_changed" }, "Mode changed"],
		[{ kind: "type_changed" }, "Type changed"],
		[
			{ kind: "renamed", oldPath: pathKey("src/backoff.ts"), edited: false },
			"Renamed from src/backoff.ts",
		],
		[
			{ kind: "renamed", oldPath: pathKey("src/backoff.ts"), edited: true },
			"Renamed from src/backoff.ts, and edited",
		],
		[
			{ kind: "copied", oldPath: pathKey("src/backoff.ts"), edited: false },
			"Copied from src/backoff.ts",
		],
		[
			{ kind: "copied", oldPath: pathKey("caf\\351.ts", [233]), edited: true },
			"Copied from caf\\351.ts, and edited",
		],
	] as const)("names %j as %s", (change, event) => {
		expect(changeEvent(change)).toBe(event);
	});

	it("names nothing for an edit, the change most commits make", () => {
		expect(changeEvent({ kind: "edited" })).toBeNull();
	});
});
