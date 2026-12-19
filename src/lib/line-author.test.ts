import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../__tests__/helpers/fake-line-authors.js";
import { pathKey } from "./file-status.js";
import {
	type BlameOptions,
	creditDetail,
	creditLabel,
	type Detection,
	GitLineAuthors,
	IgnoreListRefused,
	type IgnoreLists,
	type LineAuthor,
	LocalLineAuthors,
	SNAPSHOT_CHANGE,
} from "./line-author.js";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const SHOWN = "c0ffee0000000000000000000000000000000000";
const AUTHORED = "5eed000000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const AT_SHOWN = { type: "commit", oid: SHOWN } as const;
const CONFIGURED: IgnoreLists = { configured: true, root: false };
const PLAIN: Detection = {
	ignoreWhitespace: false,
	moves: false,
	copies: false,
};
const GIT_OPTIONS: BlameOptions = { ignoreLists: CONFIGURED, detection: PLAIN };
const TARGET = {
	kind: "blame",
	rev: AT_SHOWN,
	path: "src/backoff.ts",
	line: 12,
} as const;

function blameOfOneLine(
	overrides: {
		credit?: string;
		source_path_bytes?: number[];
		before?: { commit: string; path: string; path_bytes?: number[] };
	} = {},
) {
	return {
		runs: [
			{
				line: 12,
				count: 1,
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

describe("GitLineAuthors", () => {
	beforeEach(() => {
		vi.mocked(invoke).mockReset();
	});

	it("names who last changed the line, when, in which commit and where the text stood", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(blameOfOneLine());

		const author = await new GitLineAuthors(
			"/repo",
			() => GIT_OPTIONS,
		).authorOf(TARGET);

		expect(author).toEqual({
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

	it("asks git about that one line of the file as the target's commit holds it", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(blameOfOneLine());

		await new GitLineAuthors("/repo", () => GIT_OPTIONS).authorOf(TARGET);

		expect(invoke).toHaveBeenCalledWith("blame_lines", {
			path: "/repo",
			rev: AT_SHOWN,
			filePath: "src/backoff.ts",
			first: 12,
			last: 12,
			ignoreLists: CONFIGURED,
			detection: PLAIN,
		});
	});

	it("passes over the ignore lists chosen when it asks", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(blameOfOneLine());
		let lists = CONFIGURED;
		const authors = new GitLineAuthors("/repo", () => ({
			ignoreLists: lists,
			detection: PLAIN,
		}));
		lists = { configured: false, root: true };

		await authors.authorOf(TARGET);

		expect(invoke).toHaveBeenCalledWith(
			"blame_lines",
			expect.objectContaining({
				ignoreLists: { configured: false, root: true },
			}),
		);
	});

	it("looks past the changes chosen when it asks", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(blameOfOneLine());
		let detection = PLAIN;
		const authors = new GitLineAuthors("/repo", () => ({
			ignoreLists: CONFIGURED,
			detection,
		}));
		detection = { ignoreWhitespace: true, moves: false, copies: true };

		await authors.authorOf(TARGET);

		expect(invoke).toHaveBeenCalledWith(
			"blame_lines",
			expect.objectContaining({
				detection: { ignoreWhitespace: true, moves: false, copies: true },
			}),
		);
	});

	it("fails as a refused ignore list with git's reason when git refuses one", async () => {
		const reason = "fatal: could not open object name list: missing-revs";
		vi.mocked(invoke).mockRejectedValueOnce({
			code: "blame_ignore_list",
			message: reason,
		});

		const read = new GitLineAuthors("/repo", () => GIT_OPTIONS).authorOf(
			TARGET,
		);

		await expect(read).rejects.toBeInstanceOf(IgnoreListRefused);
		await expect(read).rejects.toThrow(reason);
	});

	it("fails with any other refusal as git gave it", async () => {
		const refusal = { code: "blame_error", message: "fatal: no such path" };
		vi.mocked(invoke).mockRejectedValueOnce(refusal);

		const read = new GitLineAuthors("/repo", () => GIT_OPTIONS).authorOf(
			TARGET,
		);

		await expect(read).rejects.toEqual(refusal);
	});

	it("keeps that the credit passed over a commit the repository ignores", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(
			blameOfOneLine({ credit: "passed_over_ignored" }),
		);

		const author = await new GitLineAuthors(
			"/repo",
			() => GIT_OPTIONS,
		).authorOf(TARGET);

		expect(author).toMatchObject({ credit: "passed_over_ignored" });
	});

	it("keys where the text stood by the bytes git holds that path as", async () => {
		const bytes = [99, 97, 102, 233, 46, 116, 115];
		vi.mocked(invoke).mockResolvedValueOnce(
			blameOfOneLine({ source_path_bytes: bytes }),
		);

		const author = await new GitLineAuthors(
			"/repo",
			() => GIT_OPTIONS,
		).authorOf(TARGET);

		expect(author).toMatchObject({
			sourcePath: pathKey("src/retry.ts", bytes),
		});
	});

	it("keys the file before the change by the bytes git holds its path as", async () => {
		const bytes = [99, 97, 102, 233, 46, 116, 115];
		vi.mocked(invoke).mockResolvedValueOnce(
			blameOfOneLine({
				before: { commit: PARENT, path: "caf\\xe9.ts", path_bytes: bytes },
			}),
		);

		const author = await new GitLineAuthors(
			"/repo",
			() => GIT_OPTIONS,
		).authorOf(TARGET);

		expect(author).toMatchObject({
			before: { commit: PARENT, path: pathKey("caf\\xe9.ts", bytes) },
		});
	});

	it("names no file before a line whose commit added the file", async () => {
		vi.mocked(invoke).mockResolvedValueOnce(
			blameOfOneLine({ before: undefined }),
		);

		const author = await new GitLineAuthors(
			"/repo",
			() => GIT_OPTIONS,
		).authorOf(TARGET);

		expect(author).toMatchObject({ before: null });
	});

	describe("authorsOf", () => {
		const EARLIER = "ea41e40000000000000000000000000000000000";
		const SPAN = { rev: AT_SHOWN, path: "src/backoff.ts", first: 3, last: 5 };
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
		const BLAME_OF_SPAN = {
			runs: [
				{
					line: 3,
					count: 2,
					commit: AUTHORED,
					source_path: "src/retry.ts",
					source_line: 9,
					credit: "changed",
				},
				{
					line: 5,
					count: 1,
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

		it("names who last changed each line of the span, in line order", async () => {
			vi.mocked(invoke).mockResolvedValueOnce(BLAME_OF_SPAN);

			const authors = await new GitLineAuthors(
				"/repo",
				() => GIT_OPTIONS,
			).authorsOf(SPAN);

			expect(authors).toMatchObject([
				{ commit: AUTHORED, name: "Ana Lima", sourceLine: 9 },
				{ commit: AUTHORED, name: "Ana Lima", sourceLine: 10 },
				{ commit: EARLIER, name: "Bo Chen", sourceLine: 5 },
			]);
		});

		it("reads the lines no commit holds yet as staged, with no author or time", async () => {
			const staged = { ...SPAN, rev: { type: "index" } } as const;
			vi.mocked(invoke).mockResolvedValueOnce({
				runs: [
					{
						line: 3,
						count: 2,
						commit: null,
						source_path: "src/backoff.ts",
						source_line: 3,
						credit: "changed",
					},
				],
				commits: {},
			});

			const changes = await new GitLineAuthors(
				"/repo",
				() => GIT_OPTIONS,
			).authorsOf(staged);

			expect(changes).toEqual([
				{ commit: null, layer: "staged", stashed: false },
				{ commit: null, layer: "staged", stashed: false },
			]);
		});

		it("asks git about the span's lines of the file as its commit holds it", async () => {
			vi.mocked(invoke).mockResolvedValueOnce(BLAME_OF_SPAN);

			await new GitLineAuthors("/repo", () => GIT_OPTIONS).authorsOf(SPAN);

			expect(invoke).toHaveBeenCalledWith("blame_lines", {
				path: "/repo",
				rev: AT_SHOWN,
				filePath: "src/backoff.ts",
				first: 3,
				last: 5,
				ignoreLists: CONFIGURED,
				detection: PLAIN,
			});
		});
	});
});

describe("creditLabel", () => {
	const NOW_MINUTE = Math.floor(1_765_000_000 / 60) + 3 * 24 * 60;

	it("names the author and how long ago they wrote the line", () => {
		expect(creditLabel(anAuthor(), NOW_MINUTE)).toBe("Ana Lima, 3d ago");
	});

	it("names the layer of a change no commit holds yet, and no author or time", () => {
		const unstaged = {
			commit: null,
			layer: "unstaged",
			stashed: false,
		} as const;

		expect(creditLabel(unstaged, NOW_MINUTE)).toBe("Uncommitted, unstaged");
	});

	it("names a change a review snapshot keeps in no layer", () => {
		expect(creditLabel(SNAPSHOT_CHANGE, NOW_MINUTE)).toBe("Uncommitted");
	});

	it("names the layer of a change a stash saved, and no author or time", () => {
		const staged = { commit: null, layer: "staged", stashed: true } as const;

		expect(creditLabel(staged, NOW_MINUTE)).toBe("Stashed, staged");
	});
});

describe("LocalLineAuthors", () => {
	const SAVED_TREE = "57a5000000000000000000000000000000000000";
	const SAVED_INDEX = "1de5000000000000000000000000000000000000";
	const STASH = new Map([
		[SAVED_TREE, { commit: null, layer: "unstaged", stashed: true }],
		[SAVED_INDEX, { commit: null, layer: "staged", stashed: true }],
	] as const);

	function changedIn(commit: string): LineAuthor {
		return { ...aLineAuthor("Ana Lima"), commit };
	}

	function stashedOver(authors: FakeLineAuthors) {
		return new LocalLineAuthors(authors, () => STASH);
	}

	it("reads a line the stash saved from the working tree as stashed and unstaged", async () => {
		const git = new FakeLineAuthors();
		git.seed(12, changedIn(SAVED_TREE));

		const change = await stashedOver(git).authorOf(TARGET);

		expect(change).toEqual({ commit: null, layer: "unstaged", stashed: true });
	});

	it("reads a line the stash saved from the index as stashed and staged", async () => {
		const git = new FakeLineAuthors();
		git.seed(12, changedIn(SAVED_INDEX));

		const change = await stashedOver(git).authorOf(TARGET);

		expect(change).toEqual({ commit: null, layer: "staged", stashed: true });
	});

	it("names who last changed a line a commit outside the stash holds", async () => {
		const git = new FakeLineAuthors();
		git.seed(12, changedIn(AUTHORED));

		const change = await stashedOver(git).authorOf(TARGET);

		expect(change).toEqual(changedIn(AUTHORED));
	});

	it("reads each line of a span the stash saved as stashed, in line order", async () => {
		const git = new FakeLineAuthors();
		git.seedAt(AT_SHOWN, 1, changedIn(AUTHORED));
		git.seedAt(AT_SHOWN, 2, changedIn(SAVED_TREE));

		const changes = await stashedOver(git).authorsOf({
			rev: AT_SHOWN,
			path: "src/backoff.ts",
			first: 1,
			last: 2,
		});

		expect(changes).toEqual([
			changedIn(AUTHORED),
			{ commit: null, layer: "unstaged", stashed: true },
		]);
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
