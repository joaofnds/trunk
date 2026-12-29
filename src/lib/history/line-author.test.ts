import { beforeEach, describe, expect, it } from "vitest";
import {
	AUTHORED,
	anAuthor,
	CHANGED_LINE,
	commitDetails,
	creditsOfOneLine,
	creditsOfSpan,
	EDITED_LINE,
	onlyChange,
	PARENT,
	PLAIN,
	SPAN,
} from "../../__tests__/helpers/history/a-line-author.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { IgnoreLists } from "../command-arguments.js";
import type { CommandError, LineCredits } from "../command-replies.js";
import { pathKey } from "../files/file-status.js";
import { TrunkError } from "../trunk-error.js";
import {
	creditDetail,
	creditLabel,
	GitLineAuthors,
	IgnoreListRefused,
	refusalDetail,
	refusalLabel,
} from "./line-author.js";

describe(GitLineAuthors, () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("names who last changed the line, when, in which commit and where the text stood", async () => {
		host.seedResponse("line_credits", creditsOfOneLine());

		const change = onlyChange(await creditsOfSpan());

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
		host.seedResponse("line_credits", creditsOfOneLine());

		await creditsOfSpan({
			side: { type: "workingTree" },
			path: pathKey("src/backoff.ts"),
			lines: { first: 3, last: 5 },
			shownId: anObjectId("1d00000000000000000000000000000000000000"),
			ignoreWhitespace: true,
		});

		expect(host.sent("line_credits")).toEqual([
			{
				path: "/repo",
				side: { type: "workingTree" },
				filePath: "src/backoff.ts",
				lines: { first: 3, last: 5 },
				ignoreWhitespace: true,
				shownId: "1d00000000000000000000000000000000000000",
				ignoreLists: "applied",
				detection: PLAIN,
			},
		]);
	});

	it("leaves the ignore lists out once the reader does", async () => {
		host.seedResponse("line_credits", creditsOfOneLine());
		let lists: IgnoreLists = "applied";
		const authors = new GitLineAuthors("/repo", () => ({
			ignoreLists: lists,
			detection: PLAIN,
		}));
		lists = "leftOut";

		await authors.creditsOf(SPAN);

		expect(host.sent("line_credits")).toMatchObject([
			{ ignoreLists: "leftOut" },
		]);
	});

	it("asks for the lines shown under the bytes git holds their path as", async () => {
		host.seedResponse("line_credits", creditsOfOneLine());
		const bytes = [99, 97, 102, 233, 46, 116, 115];

		await creditsOfSpan({ ...SPAN, path: pathKey("caf\\xe9.ts", bytes) });

		expect(host.sent("line_credits")).toMatchObject([
			{ filePath: bytes, lines: { first: 12, last: 12 } },
		]);
	});

	it("looks past the changes chosen when it asks", async () => {
		host.seedResponse("line_credits", creditsOfOneLine());
		let detection = PLAIN;
		const authors = new GitLineAuthors("/repo", () => ({
			ignoreLists: "applied",
			detection,
		}));
		detection = { ignoreWhitespace: true, moves: false, copies: true };

		await authors.creditsOf(SPAN);

		expect(host.sent("line_credits")).toMatchObject([
			{
				detection: { ignoreWhitespace: true, moves: false, copies: true },
			},
		]);
	});

	it("fails as a refused ignore list with git's reason when git refuses one", async () => {
		const reason = "fatal: could not open object name list: missing-revs";
		host.refuses("line_credits", {
			code: "blame_ignore_list",
			message: reason,
		});

		const read = creditsOfSpan();

		await expect(read).rejects.toBeInstanceOf(IgnoreListRefused);
		await expect(read).rejects.toThrow(reason);
	});

	it("fails with any other refusal as git gave it", async () => {
		const refusal: CommandError = {
			code: "blame_error",
			message: "fatal: no such path",
		};
		host.refuses("line_credits", refusal);

		await expect(creditsOfSpan()).rejects.toEqual(
			new TrunkError({ ...refusal, repositoryPath: "/repo" }),
		);
	});

	it("says why no line of the file can be credited where none can", async () => {
		host.seedResponse("line_credits", {
			status: "refused",
			reason: "filterDriver",
		});

		expect(await creditsOfSpan()).toEqual({
			status: "refused",
			reason: "filterDriver",
		});
	});

	it("keeps that the credit passed over a commit the repository ignores", async () => {
		host.seedResponse(
			"line_credits",
			creditsOfOneLine({ ...EDITED_LINE, credit: "passed_over_ignored" }),
		);

		const change = onlyChange(await creditsOfSpan());

		expect(change).toMatchObject({ credit: "passed_over_ignored" });
	});

	it("keys where the text stood by the bytes git holds that path as", async () => {
		const bytes = [99, 97, 102, 233, 46, 116, 115];
		host.seedResponse(
			"line_credits",
			creditsOfOneLine({ ...EDITED_LINE, source_path_bytes: bytes }),
		);

		const change = onlyChange(await creditsOfSpan());

		expect(change).toMatchObject({
			sourcePath: pathKey("src/retry.ts", bytes),
		});
	});

	it("keys the file before the change by the bytes git holds its path as", async () => {
		const bytes = [99, 97, 102, 233, 46, 116, 115];
		host.seedResponse(
			"line_credits",
			creditsOfOneLine({
				...CHANGED_LINE,
				before: { commit: PARENT, path: "caf\\xe9.ts", path_bytes: bytes },
			}),
		);

		const change = onlyChange(await creditsOfSpan());

		expect(change).toMatchObject({
			before: { commit: PARENT, path: pathKey("caf\\xe9.ts", bytes) },
		});
	});

	it("names no file before a line whose commit added the file", async () => {
		host.seedResponse("line_credits", creditsOfOneLine(CHANGED_LINE));

		const change = onlyChange(await creditsOfSpan());

		expect(change).toMatchObject({ before: null });
	});

	describe("over several lines", () => {
		const EARLIER = "ea41e40000000000000000000000000000000000";
		const THREE_LINES = { ...SPAN, lines: { first: 3, last: 6 } };
		const CREDITS_OF_SPAN: LineCredits = {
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
				[AUTHORED]: commitDetails("Back off before retrying", "Ana Lima"),
				[EARLIER]: commitDetails("Add the backoff", "Bo Chen"),
			},
		};

		it("names who last changed each line, or the change that wrote it, in line order", async () => {
			host.seedResponse("line_credits", CREDITS_OF_SPAN);

			const credits = await creditsOfSpan(THREE_LINES);

			expect(credits).toMatchObject({
				status: "credited",
				changes: [
					{ commit: AUTHORED, name: "Ana Lima", sourceLine: 9 },
					{ commit: AUTHORED, name: "Ana Lima", sourceLine: 10 },
					{ commit: null, kind: "staged" },
					{ commit: EARLIER, name: "Bo Chen", sourceLine: 5 },
				],
			});
		});
	});
});

describe(creditLabel, () => {
	const NOW_MINUTE = Math.floor(1_765_000_000 / 60) + 3 * 24 * 60;

	it("names the author and how long ago they wrote the line", () => {
		expect(creditLabel(anAuthor(), NOW_MINUTE)).toBe("Ana Lima, 3d ago");
	});

	it.each([
		["staged", "Staged"],
		["unstaged", "Unstaged"],
		["untracked", "Untracked"],
		["stashed", "Stashed"],
		["snapshot", "Kept by a review"],
	] as const)(
		"names a line a %s change wrote, with no author or time",
		(change, label) => {
			expect(creditLabel({ commit: null, kind: change }, NOW_MINUTE)).toBe(
				label,
			);
		},
	);
});

describe(refusalLabel, () => {
	it("names why no line of the file can be credited in a few words", () => {
		expect(refusalLabel("filterDriver")).toBe("Filtered file");
	});
});

describe(refusalDetail, () => {
	it("says in a sentence why no line of the file can be credited", () => {
		expect(refusalDetail("tooLarge")).toBe(
			"This file is too large for Trunk to name who wrote each line.",
		);
	});
});

describe(creditDetail, () => {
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
