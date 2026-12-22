import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BackendCall } from "../__tests__/helpers/backend-call.js";
import type { Detection, IgnoreLists } from "./command-arguments.js";
import { pathKey } from "./file-status.js";
import {
	type BlameOptions,
	type Credits,
	creditDetail,
	creditLabel,
	GitLineAuthors,
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	refusalDetail,
	refusalLabel,
} from "./line-author.js";
import type { ShownLines } from "./shown-file.js";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const SHOWN = "c0ffee0000000000000000000000000000000000";
const AUTHORED = "5eed000000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const AT_SHOWN = { type: "commit", oid: SHOWN } as const;
const PLAIN: Detection = {
	ignoreWhitespace: false,
	moves: false,
	copies: false,
};
const GIT_OPTIONS: BlameOptions = { ignoreLists: "applied", detection: PLAIN };
const SPAN: ShownLines = {
	side: AT_SHOWN,
	path: "src/backoff.ts",
	lines: { first: 12, last: 12 },
	shownId: null,
	ignoreWhitespace: false,
};

function creditsOfOneLine(
	overrides: {
		credit?: string;
		source_path_bytes?: number[];
		before?: { commit: string; path: string; path_bytes?: number[] };
	} = {},
) {
	return {
		status: "credited",
		runs: [
			{
				line: 12,
				count: 1,
				kind: "committed",
				commit: AUTHORED,
				source_path: "src/retry.ts",
				source_line: 9,
				credit: "changed",
				before: { commit: PARENT, path: "src/retry.ts" },
				...overrides,
			},
		],
		commits: {
			[AUTHORED]: {
				summary: "Back off before retrying",
				author_name: "Ana Lima",
				author_email: "ana@example.com",
				author_timestamp: 1_765_000_000,
				committer_name: "Bo Chen",
				committer_email: "bo@example.com",
				committer_timestamp: 1_765_100_000,
				boundary: false,
			},
		},
	};
}

/** The one line's change of what `creditsOf` read, failing the test where it
 *  read a refusal. */
function onlyChange(credits: Credits): LastChange {
	if (credits.status !== "credited") throw new Error("refused");
	const [change] = credits.changes;
	if (change === undefined) throw new Error("no line credited");

	return change;
}

describe("GitLineAuthors", () => {
	beforeEach(() => {
		vi.mocked<BackendCall>(invoke).mockReset();
	});

	function creditsOf(span: ShownLines = SPAN): Promise<Credits> {
		return new GitLineAuthors("/repo", () => GIT_OPTIONS).creditsOf(span);
	}

	it("names who last changed the line, when, in which commit and where the text stood", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(creditsOfOneLine());

		const change = onlyChange(await creditsOf());

		expect(change).toEqual({
			commit: AUTHORED,
			summary: "Back off before retrying",
			name: "Ana Lima",
			time: 1_765_000_000,
			sourcePath: "src/retry.ts",
			sourceLine: 9,
			credit: "changed",
			boundary: false,
			before: { commit: PARENT, path: "src/retry.ts" },
		});
	});

	it("asks for the span's lines as the side of the view shows them, with the version it drew and its whitespace setting", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(creditsOfOneLine());

		await creditsOf({
			side: { type: "workingTree" },
			path: "src/backoff.ts",
			lines: { first: 3, last: 5 },
			shownId: "1d00000000000000000000000000000000000000",
			ignoreWhitespace: true,
		});

		expect(invoke).toHaveBeenCalledWith("line_credits", {
			path: "/repo",
			side: { type: "workingTree" },
			filePath: "src/backoff.ts",
			first: 3,
			last: 5,
			ignoreWhitespace: true,
			shownId: "1d00000000000000000000000000000000000000",
			ignoreLists: "applied",
			detection: PLAIN,
		});
	});

	it("leaves the ignore lists out once the reader does", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(creditsOfOneLine());
		let lists: IgnoreLists = "applied";
		const authors = new GitLineAuthors("/repo", () => ({
			ignoreLists: lists,
			detection: PLAIN,
		}));
		lists = "leftOut";

		await authors.creditsOf(SPAN);

		expect(invoke).toHaveBeenCalledWith(
			"line_credits",
			expect.objectContaining({ ignoreLists: "leftOut" }),
		);
	});

	it("asks for the lines shown under the bytes git holds their path as", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(creditsOfOneLine());
		const bytes = [99, 97, 102, 233, 46, 116, 115];

		await creditsOf({ ...SPAN, path: pathKey("caf\\xe9.ts", bytes) });

		expect(invoke).toHaveBeenCalledWith(
			"line_credits",
			expect.objectContaining({ filePath: bytes, first: 12, last: 12 }),
		);
	});

	it("looks past the changes chosen when it asks", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(creditsOfOneLine());
		let detection = PLAIN;
		const authors = new GitLineAuthors("/repo", () => ({
			ignoreLists: "applied",
			detection,
		}));
		detection = { ignoreWhitespace: true, moves: false, copies: true };

		await authors.creditsOf(SPAN);

		expect(invoke).toHaveBeenCalledWith(
			"line_credits",
			expect.objectContaining({
				detection: { ignoreWhitespace: true, moves: false, copies: true },
			}),
		);
	});

	it("fails as a refused ignore list with git's reason when git refuses one", async () => {
		const reason = "fatal: could not open object name list: missing-revs";
		vi.mocked<BackendCall>(invoke).mockRejectedValueOnce({
			code: "blame_ignore_list",
			message: reason,
		});

		const read = creditsOf();

		await expect(read).rejects.toBeInstanceOf(IgnoreListRefused);
		await expect(read).rejects.toThrow(reason);
	});

	it("fails with any other refusal as git gave it", async () => {
		const refusal = { code: "blame_error", message: "fatal: no such path" };
		vi.mocked<BackendCall>(invoke).mockRejectedValueOnce(refusal);

		await expect(creditsOf()).rejects.toEqual(refusal);
	});

	it("says why no line of the file can be credited where none can", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce({
			status: "refused",
			reason: "filterDriver",
		});

		expect(await creditsOf()).toEqual({
			status: "refused",
			reason: "filterDriver",
		});
	});

	it("keeps that the credit passed over a commit the repository ignores", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(
			creditsOfOneLine({ credit: "passed_over_ignored" }),
		);

		const change = onlyChange(await creditsOf());

		expect(change).toMatchObject({ credit: "passed_over_ignored" });
	});

	it("keys where the text stood by the bytes git holds that path as", async () => {
		const bytes = [99, 97, 102, 233, 46, 116, 115];
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(
			creditsOfOneLine({ source_path_bytes: bytes }),
		);

		const change = onlyChange(await creditsOf());

		expect(change).toMatchObject({
			sourcePath: pathKey("src/retry.ts", bytes),
		});
	});

	it("keys the file before the change by the bytes git holds its path as", async () => {
		const bytes = [99, 97, 102, 233, 46, 116, 115];
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(
			creditsOfOneLine({
				before: { commit: PARENT, path: "caf\\xe9.ts", path_bytes: bytes },
			}),
		);

		const change = onlyChange(await creditsOf());

		expect(change).toMatchObject({
			before: { commit: PARENT, path: pathKey("caf\\xe9.ts", bytes) },
		});
	});

	it("names no file before a line whose commit added the file", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(
			creditsOfOneLine({ before: undefined }),
		);

		const change = onlyChange(await creditsOf());

		expect(change).toMatchObject({ before: null });
	});

	describe("over several lines", () => {
		const EARLIER = "ea41e40000000000000000000000000000000000";
		const THREE_LINES = { ...SPAN, lines: { first: 3, last: 6 } };
		const details = (summary: string, name: string) => ({
			summary,
			author_name: name,
			author_email: "dev@example.com",
			author_timestamp: 1_765_000_000,
			committer_name: name,
			committer_email: "dev@example.com",
			committer_timestamp: 1_765_000_000,
			boundary: false,
		});
		const CREDITS_OF_SPAN = {
			status: "credited",
			runs: [
				{
					line: 3,
					count: 2,
					kind: "committed",
					commit: AUTHORED,
					source_path: "src/retry.ts",
					source_line: 9,
					credit: "changed",
				},
				{ line: 5, count: 1, kind: "uncommitted", change: "staged" },
				{
					line: 6,
					count: 1,
					kind: "committed",
					commit: EARLIER,
					source_path: "src/backoff.ts",
					source_line: 5,
					credit: "changed",
				},
			],
			commits: {
				[AUTHORED]: details("Back off before retrying", "Ana Lima"),
				[EARLIER]: details("Add the backoff", "Bo Chen"),
			},
		};

		it("names who last changed each line, or the change that wrote it, in line order", async () => {
			vi.mocked<BackendCall>(invoke).mockResolvedValueOnce(CREDITS_OF_SPAN);

			const credits = await creditsOf(THREE_LINES);

			expect(credits).toMatchObject({
				status: "credited",
				changes: [
					{ commit: AUTHORED, name: "Ana Lima", sourceLine: 9 },
					{ commit: AUTHORED, name: "Ana Lima", sourceLine: 10 },
					{ commit: null, change: "staged" },
					{ commit: EARLIER, name: "Bo Chen", sourceLine: 5 },
				],
			});
		});
	});
});

describe("creditLabel", () => {
	const NOW_MINUTE = Math.floor(1_765_000_000 / 60) + 3 * 24 * 60;

	it("names the author and how long ago they wrote the line", () => {
		expect(creditLabel(anAuthor(), NOW_MINUTE)).toBe("Ana Lima, 3d ago");
	});

	it.each([
		["staged", "Staged"],
		["unstaged", "Unstaged"],
		["untracked", "Untracked"],
		["stashed", "Stashed"],
		["keptByReview", "Kept by a review"],
	] as const)(
		"names a line a %s change wrote, with no author or time",
		(change, label) => {
			expect(creditLabel({ commit: null, change }, NOW_MINUTE)).toBe(label);
		},
	);
});

describe("refusalLabel", () => {
	it("names why no line of the file can be credited in a few words", () => {
		expect(refusalLabel("filterDriver")).toBe("Filtered file");
	});
});

describe("refusalDetail", () => {
	it("says in a sentence why no line of the file can be credited", () => {
		expect(refusalDetail("tooLarge")).toBe(
			"This file is too large for Trunk to name who wrote each line.",
		);
	});
});

describe("creditDetail", () => {
	it("gives the exact time, the commit and where the text stood, a line each", () => {
		const lines = creditDetail(anAuthor(), {
			timeZone: "UTC",
			locale: "en-GB",
		});

		expect(lines.split("\n")).toEqual([
			"Ana Lima, 6 Dec 2025, 05:46:40 UTC",
			"5eed000 Back off before retrying",
			"src/retry.ts, line 9",
		]);
	});

	it("names where the text stood by its path's text", () => {
		const author = anAuthor({ sourcePath: pathKey("caf\\351.ts", [233]) });

		const lines = creditDetail(author, { timeZone: "UTC" });

		expect(lines.split("\n")[2]).toBe("caf\\351.ts, line 9");
	});

	it.each([
		[
			"passed_over_ignored",
			"Passed back over a later commit the repository's ignore list names.",
		],
		[
			"unblamable",
			"The repository's ignore list names this commit, and no earlier one holds the line.",
		],
	] as const)("says why a %s commit holds the credit", (credit, why) => {
		const lines = creditDetail(anAuthor({ credit }), { timeZone: "UTC" });

		expect(lines.split("\n").at(-1)).toBe(why);
	});

	it("says the line may be older where history ends at the commit", () => {
		const lines = creditDetail(anAuthor({ boundary: true }), {
			timeZone: "UTC",
		});

		expect(lines.split("\n").at(-1)).toBe(
			"History ends at this commit, so the line may be older.",
		);
	});
});

function anAuthor(overrides: Partial<LineAuthor> = {}): LineAuthor {
	return {
		commit: AUTHORED,
		summary: "Back off before retrying",
		name: "Ana Lima",
		time: 1_765_000_000,
		sourcePath: "src/retry.ts",
		sourceLine: 9,
		credit: "changed",
		boundary: false,
		before: null,
		...overrides,
	};
}
