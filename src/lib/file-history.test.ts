import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { aFileChange } from "../__tests__/helpers/fake-file-histories.js";
import { hunkOf } from "../__tests__/helpers/hunk-of.js";
import {
	changeEvent,
	changesMatching,
	GitFileHistories,
} from "./file-history.js";
import { pathKey } from "./file-status.js";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const TIP = "c0ffee0000000000000000000000000000000000";
const CHANGED = "5eed000000000000000000000000000000000000";
const LATIN1_NAME = [99, 97, 102, 233, 46, 116, 115];

function pageOf(change: Record<string, unknown>, more = false) {
	return {
		changes: [
			{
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
				...change,
			},
		],
		more,
	};
}

describe("GitFileHistories", () => {
	beforeEach(() => {
		vi.mocked(invoke).mockReset();
	});

	it("names each change's commit, author, time and the path the file had there", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(pageOf({}, true));

		const page = await new GitFileHistories("/repo").pageOf(
			{ commit: TIP, path: "src/retry.ts" },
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
		vi.mocked(invoke).mockResolvedValueOnce(pageOf({}));

		await new GitFileHistories("/repo").pageOf(
			{ commit: TIP, path: "src/retry.ts" },
			100,
		);

		expect(invoke).toHaveBeenCalledWith("file_history", {
			path: "/repo",
			commit: TIP,
			filePath: "src/retry.ts",
			skip: 100,
		});
	});

	it("keeps where a renamed file came from and whether its text changed too", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(
			pageOf({ kind: "renamed", old_path: "src/backoff.ts", edited: false }),
		);

		const page = await new GitFileHistories("/repo").pageOf(
			{ commit: TIP, path: "src/retry.ts" },
			0,
		);

		expect(page.changes[0]?.change).toEqual({
			kind: "renamed",
			oldPath: "src/backoff.ts",
			edited: false,
		});
	});

	describe("when git holds a path as bytes", () => {
		const shown = "caf\\351.ts";

		it("asks for the file by those bytes", async () => {
			vi.mocked(invoke).mockResolvedValueOnce(pageOf({}));

			await new GitFileHistories("/repo").pageOf(
				{ commit: TIP, path: pathKey(shown, LATIN1_NAME) },
				0,
			);

			expect(invoke).toHaveBeenCalledWith(
				"file_history",
				expect.objectContaining({ filePath: LATIN1_NAME }),
			);
		});

		it("keys the path each change names by its bytes", async () => {
			vi.mocked(invoke).mockResolvedValueOnce(
				pageOf({
					path: shown,
					path_bytes: LATIN1_NAME,
					kind: "copied",
					old_path: shown,
					old_path_bytes: LATIN1_NAME,
					edited: true,
				}),
			);

			const page = await new GitFileHistories("/repo").pageOf(
				{ commit: TIP, path: "src/retry.ts" },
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
			path: "src/retry.ts",
			lines: { first: 12, last: 30 },
		};

		it("asks git for the changes to the lines from the file's commit, after the ones already shown", async () => {
			vi.mocked(invoke).mockResolvedValueOnce(pageOf({ ranges: [] }));

			await new GitFileHistories("/repo").pageOf(LINES, 100);

			expect(invoke).toHaveBeenCalledWith("line_history", {
				path: "/repo",
				commit: TIP,
				filePath: "src/retry.ts",
				lines: { first: 12, last: 30 },
				skip: 100,
			});
		});

		it("numbers the lines as each change left them and marks the ones it wrote", async () => {
			vi.mocked(invoke).mockResolvedValueOnce(
				pageOf({
					ranges: [
						{
							start: 12,
							lines: [
								{ text: "const base = 100;", changed: false },
								{ text: "const max = 2500;", changed: true },
							],
						},
						{ start: 30, lines: [{ text: "}", changed: false }] },
					],
				}),
			);

			const page = await new GitFileHistories("/repo").pageOf(LINES, 0);

			expect(page.changes[0]?.lines).toEqual([
				{ number: 12, text: "const base = 100;", written: false },
				{ number: 13, text: "const max = 2500;", written: true },
				{ number: 30, text: "}", written: false },
			]);
		});
	});

	it("lists every file the revision holds, as git names them", async () => {
		const held = [
			{ path: "src/retry.ts" },
			{ path: "caf\\351.ts", path_bytes: LATIN1_NAME },
		];
		vi.mocked(invoke).mockResolvedValueOnce(held);

		const files = await new GitFileHistories("/repo").filesAt(TIP);

		expect(invoke).toHaveBeenCalledWith("list_revision_files", {
			path: "/repo",
			commit: TIP,
		});
		expect(files).toEqual(held);
	});

	describe("hunksBetween", () => {
		const BASE = "decade0000000000000000000000000000000000";
		const FILE = { commit: CHANGED, path: "src/backoff.ts" };

		it("asks git for the file's change from the base with no context lines", async () => {
			vi.mocked(invoke).mockResolvedValueOnce([]);

			await new GitFileHistories("/repo").hunksBetween(BASE, FILE);

			expect(invoke).toHaveBeenCalledWith("diff_compare_file", {
				path: "/repo",
				baseOid: BASE,
				targetOid: CHANGED,
				filePath: "src/backoff.ts",
				options: {
					contextLines: 0,
					ignoreWhitespace: false,
					showFullFile: false,
				},
			});
		});

		it("returns the hunks of the file's change", async () => {
			const hunk = hunkOf("@@ -3,2 +3,4 @@");
			vi.mocked(invoke).mockResolvedValueOnce([{ hunks: [hunk] }]);

			const hunks = await new GitFileHistories("/repo").hunksBetween(
				BASE,
				FILE,
			);

			expect(hunks).toEqual([hunk]);
		});

		it("returns none where the file reads the same in both", async () => {
			vi.mocked(invoke).mockResolvedValueOnce([]);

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
			path: "src/retry.ts",
			lines: { first: 3, last: 5 },
			shownId: "abc0000000000000000000000000000000000000",
			ignoreWhitespace: true,
		} as const;

		it("asks for the lines of the side shown, as the view drew them", async () => {
			vi.mocked(invoke).mockResolvedValueOnce({
				status: "pressed",
				steps: [],
				starts: [],
			});

			await new GitFileHistories("/repo").press(SHOWN);

			expect(invoke).toHaveBeenCalledWith("history_press", {
				path: "/repo",
				side: { type: "workingTree" },
				filePath: "src/retry.ts",
				first: 3,
				last: 5,
				ignoreWhitespace: true,
				shownId: "abc0000000000000000000000000000000000000",
			});
		});

		it("names each uncommitted change it passed and each start below them", async () => {
			vi.mocked(invoke).mockResolvedValueOnce({
				status: "pressed",
				steps: [
					{
						change: "unstaged",
						unlisted: true,
						hunk_count: 1,
						hunks: [
							{
								old_start: 4,
								old_lines: 1,
								new_start: 4,
								new_lines: 1,
								removed: ["retry();"],
								added: ["retry(jitter);"],
							},
						],
					},
				],
				starts: [
					{
						commit: TIP,
						path: "src/retry.ts",
						lines: { first: 3, last: 5 },
						branch: "main",
					},
				],
			});

			const pressed = await new GitFileHistories("/repo").press(SHOWN);

			expect(pressed).toEqual({
				status: "pressed",
				steps: [
					{
						change: "unstaged",
						unlisted: true,
						hunkCount: 1,
						hunks: [
							{
								oldStart: 4,
								oldLines: 1,
								newStart: 4,
								newLines: 1,
								removed: ["retry();"],
								added: ["retry(jitter);"],
							},
						],
					},
				],
				starts: [
					{
						commit: TIP,
						path: "src/retry.ts",
						lines: { first: 3, last: 5 },
						branch: "main",
					},
				],
			});
		});

		it("says why where no line of the file can be followed", async () => {
			vi.mocked(invoke).mockResolvedValueOnce({
				status: "refused",
				reason: "binary",
			});

			const pressed = await new GitFileHistories("/repo").press(SHOWN);

			expect(pressed).toEqual({ status: "refused", reason: "binary" });
		});

		it("sends a path git holds as bytes as those bytes", async () => {
			vi.mocked(invoke).mockResolvedValueOnce({
				status: "refused",
				reason: "pathNotUtf8",
			});

			await new GitFileHistories("/repo").press({
				...SHOWN,
				path: pathKey("caf\\xe9.ts", LATIN1_NAME),
			});

			expect(invoke).toHaveBeenCalledWith(
				"history_press",
				expect.objectContaining({ filePath: LATIN1_NAME }),
			);
		});
	});

	describe("fileStarts", () => {
		const SHOWN = { side: { type: "index" }, path: "src/retry.ts" } as const;

		it("asks where the history of the file the side shows starts", async () => {
			vi.mocked(invoke).mockResolvedValueOnce([]);

			await new GitFileHistories("/repo").fileStarts(SHOWN);

			expect(invoke).toHaveBeenCalledWith("file_history_starts", {
				path: "/repo",
				side: { type: "index" },
				filePath: "src/retry.ts",
			});
		});

		it("keys each start's path, as bytes where git holds it as bytes", async () => {
			vi.mocked(invoke).mockResolvedValueOnce([
				{ commit: TIP, path: "src/retry.ts", branch: null },
				{
					commit: CHANGED,
					path: "caf\\xe9.ts",
					path_bytes: LATIN1_NAME,
					branch: null,
				},
			]);

			const starts = await new GitFileHistories("/repo").fileStarts(SHOWN);

			expect(starts).toEqual([
				{ commit: TIP, path: "src/retry.ts" },
				{ commit: CHANGED, path: pathKey("caf\\xe9.ts", LATIN1_NAME) },
			]);
		});

		it("names the branch a start is the tip of", async () => {
			vi.mocked(invoke).mockResolvedValueOnce([
				{ commit: TIP, path: "src/retry.ts", branch: "main" },
				{ commit: CHANGED, path: "src/retry.ts", branch: "quiet" },
			]);

			const starts = await new GitFileHistories("/repo").fileStarts(SHOWN);

			expect(starts).toEqual([
				{ commit: TIP, path: "src/retry.ts", branch: "main" },
				{ commit: CHANGED, path: "src/retry.ts", branch: "quiet" },
			]);
		});
	});
});

describe("changeEvent", () => {
	it.each([
		[{ kind: "added" }, "Added"],
		[{ kind: "deleted" }, "Deleted"],
		[{ kind: "mode_changed" }, "Mode changed"],
		[{ kind: "type_changed" }, "Type changed"],
		[
			{ kind: "renamed", oldPath: "src/backoff.ts", edited: false },
			"Renamed from src/backoff.ts",
		],
		[
			{ kind: "renamed", oldPath: "src/backoff.ts", edited: true },
			"Renamed from src/backoff.ts, and edited",
		],
		[
			{ kind: "copied", oldPath: "src/backoff.ts", edited: false },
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

describe("changesMatching", () => {
	const JITTER = aFileChange(TIP, { summary: "Retry with jitter" });
	const RENAME = aFileChange(CHANGED, {
		summary: "Name the module for what it does",
		authorName: "Bo Chen",
	});
	const CHANGES = [JITTER, RENAME];

	it("keeps every change while the query is blank", () => {
		expect(changesMatching("  ", CHANGES)).toEqual(CHANGES);
	});

	it.each([
		["a word of its subject, in any case", "JITTER", [JITTER]],
		["its author", "bo ch", [RENAME]],
		["a part of its SHA", "5eed", [RENAME]],
	])("finds a change by %s", (_, query, found) => {
		expect(changesMatching(query, CHANGES)).toEqual(found);
	});

	it("ignores the spaces around the query", () => {
		expect(changesMatching(" jitter ", CHANGES)).toEqual([JITTER]);
	});

	it("finds nothing where no subject, author or SHA holds the query", () => {
		expect(changesMatching("deploy", CHANGES)).toEqual([]);
	});
});
