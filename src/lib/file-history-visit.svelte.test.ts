import { beforeEach, describe, expect, it } from "vitest";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { hunkOf } from "../__tests__/helpers/hunk-of.js";
import type {
	CharacterHistory,
	ChosenReading,
	FollowedMatch,
	PossibleMatch,
	TextEdit,
} from "./character-history.js";
import type { FileAtCommit } from "./file-history.js";
import { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { LineAuthor } from "./line-author.js";
import { _resetToasts, toasts } from "./toast.svelte.js";

const TIP = "c0ffee0000000000000000000000000000000000";
const RETRY = { commit: TIP, path: "src/retry.ts" };
const NEWEST = aFileChange(TIP);
const MIDDLE = aFileChange("5eed000000000000000000000000000000000000");
const OLDEST = aFileChange("decade0000000000000000000000000000000000", {
	change: { kind: "added" },
});
const EARLIER = { commit: MIDDLE.commit, path: "src/retry.ts" };

function creditTo(
	change: { commit: string; path: string },
	line: number,
	before: FileAtCommit | null = null,
): LineAuthor {
	return {
		commit: change.commit,
		summary: "Back off before retrying",
		name: "Ana Lima",
		time: 1_765_000_000,
		sourcePath: change.path,
		sourceLine: line,
		credit: "changed",
		boundary: false,
		before,
	};
}

const NOTHING_TO_REOPEN = () => Promise.resolve();

const BACKOFF = { commit: TIP, path: "src/backoff.ts" };
const RENAME = aFileChange(TIP, {
	path: "src/backoff.ts",
	change: { kind: "renamed", oldPath: "src/retry.ts", edited: false },
});

const IMPLEMENTATION = aChangedFile("src/retry.ts");
const TEST = aChangedFile("src/retry.test.ts");
const NOTES = aChangedFile("docs/retry.md", "Added");
const FILES_AT_TIP = [NOTES, IMPLEMENTATION, TEST];
const FILES_EARLIER = [IMPLEMENTATION];

const RETRY_TEST = { commit: TIP, path: "src/retry.test.ts" };
const TEST_NEWEST = aFileChange(TIP, { path: "src/retry.test.ts" });
const TEST_ADDED = aFileChange("feed000000000000000000000000000000000000", {
	path: "src/retry.test.ts",
	change: { kind: "added" },
});
const THE_IMPLEMENTATION_AT_TIP = {
	commit: TIP,
	path: "src/retry.ts",
	line: null,
};

const RETRY_LINES = { ...RETRY, lines: { first: 12, last: 13 } };
const LINES_WRITTEN = aFileChange(TIP, {
	lines: [
		{ number: 12, text: "const base = 100;", written: false },
		{ number: 13, text: "const max = 2500;", written: true },
	],
});
const LINES_CUT = aFileChange(MIDDLE.commit, {
	lines: [
		{ number: 14, text: "const base = 100;", written: false },
		{ number: 15, text: "const max = 1500;", written: false },
	],
});
const LINES_JOINED = aFileChange(OLDEST.commit, { lines: [] });

const RETRY_CHARACTERS = {
	...RETRY,
	characters: { line: 13, text: "const max = 2500;", from: 12, to: 16 },
};
const WROTE_2500: TextEdit = {
	kind: "edit",
	author: creditTo(RETRY, 13),
	line: "const max = 2500;",
	changes: [{ wrote: { from: 12, to: 16 }, earlier: null }],
};
const TRACE: CharacterHistory = {
	runs: [{ text: "2500", origin: WROTE_2500 }],
	events: [WROTE_2500],
};
const MATCH: PossibleMatch = {
	kind: "possible_match",
	author: creditTo(RETRY, 13),
	line: "const max = 2500;",
	characters: { from: 12, to: 16 },
	readings: [
		{
			kind: "earlier",
			line: 13,
			lineText: "const max = 1500;",
			from: 12,
			to: 16,
		},
		{ kind: "written" },
	],
};
const FOLLOWED_EARLIER: ChosenReading = {
	match: MATCH,
	reading: MATCH.readings[0],
};
const FOLLOWED_WRITTEN: ChosenReading = {
	match: { ...MATCH, characters: { from: 12, to: 13 } },
	reading: { kind: "written" },
};

function followedOf(choice: ChosenReading): FollowedMatch {
	return {
		kind: "followed_match",
		author: choice.match.author,
		line: choice.match.line,
		characters: choice.match.characters,
		choice,
	};
}

const FOLLOWING_EARLIER = {
	...RETRY_CHARACTERS,
	chosen: [FOLLOWED_EARLIER],
};
const FOLLOWING_BOTH = {
	...RETRY_CHARACTERS,
	chosen: [FOLLOWED_EARLIER, FOLLOWED_WRITTEN],
};
const TRACE_FOLLOWED: CharacterHistory = {
	runs: [{ text: "2500", origin: WROTE_2500 }],
	events: [followedOf(FOLLOWED_EARLIER), WROTE_2500],
};

const README_AT_TIP = { commit: TIP, path: "README.md" };
const README_ADDED = aFileChange("ba5e000000000000000000000000000000000000", {
	path: "README.md",
	change: { kind: "added" },
});
const HELD_AT_TIP = [
	{ path: "README.md" },
	{ path: "src/retry.test.ts" },
	{ path: "src/retry.ts" },
];
const HELD_EARLIER = [{ path: "src/retry.ts" }];
const THE_README_ADDED = {
	commit: README_ADDED.commit,
	path: "README.md",
	line: null,
};

describe("FileHistoryVisit", () => {
	const histories = new FakeFileHistories();

	beforeEach(() => {
		histories.reset();
		histories.seed(RETRY, [NEWEST, MIDDLE, OLDEST]);
		histories.seed(BACKOFF, [RENAME]);
		histories.seed(RETRY_TEST, [TEST_NEWEST, TEST_ADDED]);
		histories.seedFiles(TIP, FILES_AT_TIP);
		histories.seedFiles(MIDDLE.commit, FILES_EARLIER);
		histories.seed(README_AT_TIP, [README_ADDED]);
		histories.seedFilesAt(TIP, HELD_AT_TIP);
		histories.seedFilesAt(MIDDLE.commit, HELD_EARLIER);
		histories.seed(RETRY_LINES, [LINES_WRITTEN, LINES_CUT, LINES_JOINED]);
		histories.seed(RETRY_CHARACTERS, [LINES_WRITTEN]);
		histories.seedTrace(RETRY_CHARACTERS, TRACE);
		histories.seedTrace(FOLLOWING_EARLIER, TRACE_FOLLOWED);
	});

	it("lists the changes to a run of the file's lines from its commit back", async () => {
		const visit = new FileHistoryVisit({ histories });

		await visit.open(RETRY_LINES);

		expect(visit.file).toEqual(RETRY_LINES);
		expect(visit.changes).toEqual([LINES_WRITTEN, LINES_CUT, LINES_JOINED]);
	});

	it("lists the commits the trace of selected characters met, beside the trace", async () => {
		const visit = new FileHistoryVisit({ histories });

		await visit.open(RETRY_CHARACTERS);

		expect(visit.file).toEqual(RETRY_CHARACTERS);
		expect(visit.changes).toEqual([LINES_WRITTEN]);
		expect(visit.trace).toEqual(TRACE);
	});

	it("drops the trace as soon as it lists another history", async () => {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY_CHARACTERS);
		histories.hold();

		void visit.open(RETRY_LINES);

		expect(visit.trace).toBeUndefined();
	});

	it("holds no trace once closed", async () => {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY_CHARACTERS);

		visit.close();

		expect(visit.trace).toBeUndefined();
	});

	it("lists the file's changes from its commit back", async () => {
		const visit = new FileHistoryVisit({ histories });

		await visit.open(RETRY);

		expect(visit.file).toEqual(RETRY);
		expect(visit.status).toEqual({ status: "ready" });
		expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
	});

	it("is loading while another file's history is read", async () => {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		histories.hold();

		void visit.open(BACKOFF);

		expect(visit.status).toEqual({ status: "loading" });
		expect(visit.changes).toEqual([]);
	});

	it("reads older changes after the ones listed", async () => {
		histories.pageSize = 2;
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);

		await visit.loadOlder();

		expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		expect(visit.more).toBe(false);
	});

	it("says older changes follow a page that does not reach the first one", async () => {
		histories.pageSize = 2;
		const visit = new FileHistoryVisit({ histories });

		await visit.open(RETRY);

		expect(visit.more).toBe(true);
	});

	it("drops the history of a file the reader moved on from", async () => {
		const visit = new FileHistoryVisit({ histories });
		histories.hold();
		const left = visit.open(RETRY);
		const opened = visit.open(BACKOFF);

		histories.releaseLatestFirst();
		await Promise.all([left, opened]);

		expect(visit.file).toEqual(BACKOFF);
		expect(visit.changes).toEqual([RENAME]);
	});

	it("reads older changes of a file opened while another's were read", async () => {
		histories.pageSize = 1;
		histories.seed(EARLIER, [MIDDLE, OLDEST]);
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		histories.hold();
		const olderOfLeft = visit.loadOlder();
		const opened = visit.open(EARLIER);
		histories.releaseLatest();
		await opened;

		void visit.loadOlder();

		expect(histories.asked.at(-1)).toEqual({ file: EARLIER, skip: 1 });
		histories.release();
		await olderOfLeft;
	});

	describe("lists", () => {
		it("the file whose history it opened", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY);

			expect(visit.lists(RETRY)).toBe(true);
		});

		it("no other file, nor the same file from another commit", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY);

			expect(visit.lists(BACKOFF)).toBe(false);
			expect(visit.lists(EARLIER)).toBe(false);
		});

		it("not the whole file while it lists a run of its lines", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY_LINES);

			expect(visit.lists(RETRY)).toBe(false);
			expect(visit.lists(RETRY_LINES)).toBe(true);
		});

		it("no other run of the file's lines, starting or ending elsewhere", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY_LINES);

			expect(visit.lists({ ...RETRY, lines: { first: 11, last: 13 } })).toBe(
				false,
			);
			expect(visit.lists({ ...RETRY, lines: { first: 12, last: 14 } })).toBe(
				false,
			);
		});

		it("no other selection on the line, nor the line's whole history", async () => {
			const visit = new FileHistoryVisit({ histories });
			const { characters } = RETRY_CHARACTERS;

			await visit.open(RETRY_CHARACTERS);

			expect(visit.lists(RETRY_CHARACTERS)).toBe(true);
			expect(
				visit.lists({ ...RETRY, characters: { ...characters, from: 13 } }),
			).toBe(false);
			expect(
				visit.lists({ ...RETRY, characters: { ...characters, to: 15 } }),
			).toBe(false);
			expect(
				visit.lists({ ...RETRY, characters: { ...characters, line: 14 } }),
			).toBe(false);
			expect(visit.lists({ ...RETRY, lines: { first: 13, last: 13 } })).toBe(
				false,
			);
		});

		it("no file once closed", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			visit.close();

			expect(visit.lists(RETRY)).toBe(false);
		});
	});

	describe("when the history cannot be read", () => {
		it("says why", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY);

			expect(visit.status).toEqual({
				status: "failed",
				message: "git exited with status 128",
			});
		});

		it("reads it again on retry", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			histories.reset();
			histories.seed(RETRY, [NEWEST]);

			await visit.retry();

			expect(visit.changes).toEqual([NEWEST]);
		});
	});

	describe("show", () => {
		it("shows the version the reader chose, from its top", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			visit.show(MIDDLE);

			expect(visit.version).toEqual({
				commit: MIDDLE.commit,
				path: "src/retry.ts",
				line: null,
			});
			expect(visit.chosen).toBe(1);
		});

		describe("when the history follows a run of lines", () => {
			it("shows the version at the first line the change wrote", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY_LINES);

				visit.show(LINES_WRITTEN);

				expect(visit.version?.line).toBe(13);
			});

			it("shows the version at the first of the lines where the change wrote none of them", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY_LINES);

				visit.show(LINES_CUT);

				expect(visit.version?.line).toBe(14);
			});

			it("shows a merge that changed the lines while joining from the file's top", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY_LINES);

				visit.show(LINES_JOINED);

				expect(visit.version?.line).toBeNull();
			});
		});

		it("shows no version until the reader chooses one", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY);

			expect(visit.version).toBeNull();
			expect(visit.chosen).toBe(-1);
		});
	});

	describe("older", () => {
		it("shows the change before the chosen one", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);

			await visit.older();

			expect(visit.version?.commit).toBe(MIDDLE.commit);
		});

		it("reads the next page to step past the last listed change", async () => {
			histories.pageSize = 2;
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(MIDDLE);

			await visit.older();

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("stays at the change that added the file", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(OLDEST);

			await visit.older();

			expect(visit.version?.commit).toBe(OLDEST.commit);
			expect(visit.canStepOlder).toBe(false);
		});
	});

	describe("newer", () => {
		it("shows the change after the chosen one", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(OLDEST);

			visit.newer();

			expect(visit.version?.commit).toBe(MIDDLE.commit);
		});

		it("stays at the newest change", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);

			visit.newer();

			expect(visit.version?.commit).toBe(NEWEST.commit);
			expect(visit.canStepNewer).toBe(false);
		});
	});

	describe("changedFiles", () => {
		it("lists the files the commit of the version read changed", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.show(NEWEST);

			expect(visit.changedFiles).toEqual({
				status: "ready",
				files: FILES_AT_TIP,
			});
		});

		it("lists none while the reader reads the diff they came from", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY);

			expect(visit.changedFiles).toBeNull();
		});

		it("is loading while the commit's files are read", async () => {
			histories.holdFiles();
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			void visit.show(NEWEST);

			expect(visit.changedFiles).toEqual({ status: "loading" });
		});

		it("lists those of the commit the reader steps to", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.older();

			expect(visit.changedFiles).toEqual({
				status: "ready",
				files: FILES_EARLIER,
			});
		});

		it("drops the files of a commit the reader moved on from", async () => {
			histories.holdFiles();
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			const tip = visit.show(NEWEST);
			const earlier = visit.show(MIDDLE);

			histories.releaseFilesLatestFirst();
			await Promise.all([tip, earlier]);

			expect(visit.changedFiles).toEqual({
				status: "ready",
				files: FILES_EARLIER,
			});
		});

		it("reads a commit's files once while the reader moves among them", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(histories.askedFiles).toEqual([TIP]);
		});

		it("lists none once the reader is back on the diff", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.backToDiff();

			expect(visit.changedFiles).toBeNull();
		});

		describe("when they cannot be read", () => {
			it("says why", async () => {
				histories.failFilesOf(TIP, "object not found");
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);

				await visit.show(NEWEST);

				expect(visit.changedFiles).toEqual({
					status: "failed",
					message: "object not found",
				});
			});

			it("reads them again on retry", async () => {
				histories.failFilesOf(TIP, "object not found");
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				await visit.show(NEWEST);
				histories.reset();
				histories.seedFiles(TIP, FILES_AT_TIP);

				await visit.retryChangedFiles();

				expect(visit.changedFiles).toEqual({
					status: "ready",
					files: FILES_AT_TIP,
				});
			});
		});
	});

	describe("showFile", () => {
		it("shows another file the commit changed, from its top", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(visit.version).toEqual({
				commit: TIP,
				path: "src/retry.test.ts",
				line: null,
			});
		});

		it("keeps the history listed with the commit's version chosen", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(visit.file).toEqual(RETRY);
			expect(visit.chosen).toBe(0);
		});

		it("steps back to the history's own file in an older version", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");

			await visit.older();

			expect(visit.version?.path).toBe("src/retry.ts");
		});

		it("is a visit Back returns from", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");

			await visit.back();

			expect(visit.version?.path).toBe("src/retry.ts");
		});

		it("shows nothing while the reader reads the diff they came from", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.showFile("src/retry.test.ts");

			expect(visit.version).toBeNull();
		});
	});

	describe("nextFile", () => {
		it("shows the file listed after the one shown", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.nextFile();

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});

		it("stays at the last file", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");

			await visit.nextFile();

			expect(visit.version?.path).toBe("src/retry.test.ts");
			expect(visit.canStepNextFile).toBe(false);
		});
	});

	describe("previousFile", () => {
		it("shows the file listed before the one shown", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.previousFile();

			expect(visit.version?.path).toBe("docs/retry.md");
		});

		it("stays at the first file", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("docs/retry.md");

			await visit.previousFile();

			expect(visit.version?.path).toBe("docs/retry.md");
			expect(visit.canStepPreviousFile).toBe(false);
		});

		it("has no file to step to while the commit's files are read", async () => {
			histories.holdFiles();
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			void visit.show(NEWEST);

			expect(visit.canStepPreviousFile).toBe(false);
			expect(visit.canStepNextFile).toBe(false);
		});
	});

	describe("follow", () => {
		async function readingTheTest(): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");
			return visit;
		}

		it("lists the history of the file shown from the commit it is read in", async () => {
			const visit = await readingTheTest();

			await visit.follow();

			expect(visit.file).toEqual(RETRY_TEST);
			expect(visit.changes).toEqual([TEST_NEWEST, TEST_ADDED]);
		});

		it("keeps the version shown, chosen in the history it lists", async () => {
			const visit = await readingTheTest();

			await visit.follow();

			expect(visit.version).toEqual({
				commit: TIP,
				path: "src/retry.test.ts",
				line: null,
			});
			expect(visit.chosen).toBe(0);
		});

		it("keeps the way back to the version of the history's file in that commit", async () => {
			const visit = await readingTheTest();

			await visit.follow();

			expect(visit.followedFrom).toEqual(THE_IMPLEMENTATION_AT_TIP);
		});

		it("keeps the way back while the history it leaves is still read", async () => {
			const visit = new FileHistoryVisit({ histories });
			histories.hold();
			void visit.showLastChange(creditTo(NEWEST, 12));
			await visit.showFile("src/retry.test.ts");

			void visit.follow();

			expect(visit.followedFrom).toEqual({
				commit: TIP,
				path: "src/retry.ts",
				line: 12,
			});
		});

		it("keeps the way back to the line the reader read there", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.showLastChange(creditTo(NEWEST, 12));
			await visit.showFile("src/retry.test.ts");

			await visit.follow();

			expect(visit.followedFrom).toEqual({
				commit: TIP,
				path: "src/retry.ts",
				line: 12,
			});
		});

		it("keeps the way back while the reader steps through the followed history", async () => {
			const visit = await readingTheTest();
			await visit.follow();

			await visit.older();

			expect(visit.version?.commit).toBe(TEST_ADDED.commit);
			expect(visit.followedFrom).toEqual(THE_IMPLEMENTATION_AT_TIP);
		});

		it("is a visit Back returns from", async () => {
			const visit = await readingTheTest();
			await visit.follow();

			await visit.back();

			expect(visit.file).toEqual(RETRY);
			expect(visit.version?.path).toBe("src/retry.test.ts");
			expect(visit.followedFrom).toBeNull();
		});

		it("leaves the history alone while it shows the file it lists", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.follow();

			expect(visit.file).toEqual(RETRY);
			expect(visit.canGoBack).toBe(false);
			expect(visit.followedFrom).toBeNull();
		});

		it("leaves the history alone while the reader reads the diff they came from", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.follow();

			expect(visit.file).toEqual(RETRY);
			expect(visit.followedFrom).toBeNull();
		});
	});

	describe("followMatch", () => {
		it("lists the history again, following the reading chosen", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY_CHARACTERS);

			await visit.followMatch(MATCH, MATCH.readings[0]);

			expect(visit.file).toEqual(FOLLOWING_EARLIER);
			expect(visit.trace).toEqual(TRACE_FOLLOWED);
		});

		it("follows the readings already chosen ahead of the new one", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(FOLLOWING_EARLIER);

			await visit.followMatch(FOLLOWED_WRITTEN.match, { kind: "written" });

			expect(visit.file?.chosen).toEqual(FOLLOWING_BOTH.chosen);
		});

		it("lists the same history where it follows no characters", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY_LINES);

			await visit.followMatch(MATCH, MATCH.readings[0]);

			expect(visit.file).toEqual(RETRY_LINES);
		});
	});

	describe("stopAt", () => {
		it("stops following the match, and every one chosen after it", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(FOLLOWING_BOTH);

			await visit.stopAt(followedOf(FOLLOWED_EARLIER));

			expect(visit.file?.chosen).toEqual([]);
			expect(visit.trace).toEqual(TRACE);
		});

		it("keeps following the matches chosen before it", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(FOLLOWING_BOTH);

			await visit.stopAt(followedOf(FOLLOWED_WRITTEN));

			expect(visit.file?.chosen).toEqual([FOLLOWED_EARLIER]);
		});

		it("lists the same history where the match followed is not one it chose", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(FOLLOWING_EARLIER);

			await visit.stopAt(followedOf({ ...FOLLOWED_EARLIER }));

			expect(visit.file).toBe(FOLLOWING_EARLIER);
		});
	});

	describe("filesAtStart", () => {
		it("lists every file the revision the history starts from holds", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.listFilesAtStart();

			expect(visit.filesAtStart).toEqual({
				status: "ready",
				files: HELD_AT_TIP,
			});
		});

		it("is loading while they are read", async () => {
			histories.holdFilesAt();
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			void visit.listFilesAtStart();

			expect(visit.filesAtStart).toEqual({ status: "loading" });
		});

		it("reads a revision's files once", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.listFilesAtStart();

			await visit.listFilesAtStart();

			expect(histories.askedFilesAt).toEqual([TIP]);
		});

		it("lists those of the revision the history starts from now", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.listFilesAtStart();
			await visit.open(EARLIER);

			await visit.listFilesAtStart();

			expect(visit.filesAtStart).toEqual({
				status: "ready",
				files: HELD_EARLIER,
			});
		});

		it("drops the files of a revision the history no longer starts from", async () => {
			histories.holdFilesAt();
			const visit = new FileHistoryVisit({ histories });
			await visit.open(EARLIER);
			const earlier = visit.listFilesAtStart();
			await visit.open(RETRY);
			const tip = visit.listFilesAtStart();

			histories.releaseFilesAt();
			await Promise.all([earlier, tip]);

			expect(visit.filesAtStart).toEqual({
				status: "ready",
				files: HELD_AT_TIP,
			});
		});

		describe("when they cannot be read", () => {
			it("says why", async () => {
				histories.failFilesAt(TIP, "object not found");
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);

				await visit.listFilesAtStart();

				expect(visit.filesAtStart).toEqual({
					status: "failed",
					message: "object not found",
				});
			});

			it("reads them again on retry", async () => {
				histories.failFilesAt(TIP, "object not found");
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				await visit.listFilesAtStart();
				histories.reset();
				histories.seedFilesAt(TIP, HELD_AT_TIP);

				await visit.retryFilesAtStart();

				expect(visit.filesAtStart).toEqual({
					status: "ready",
					files: HELD_AT_TIP,
				});
			});
		});
	});

	describe("chooseFile", () => {
		it("lists the chosen file's history from the revision the history starts from", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.chooseFile("README.md");

			expect(visit.file).toEqual(README_AT_TIP);
			expect(visit.changes).toEqual([README_ADDED]);
		});

		it("shows the newest version of the chosen file", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.chooseFile("README.md");

			expect(visit.version).toEqual(THE_README_ADDED);
		});

		it("keeps the version the reader moved to while an earlier choice was read", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			histories.hold();
			const readme = visit.chooseFile("README.md");
			const test = visit.chooseFile("src/retry.test.ts");
			histories.releaseLatest();
			await test;
			await visit.older();

			histories.release();
			await readme;

			expect(visit.version?.commit).toBe(TEST_ADDED.commit);
		});

		it("does nothing for the file the history lists", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(MIDDLE);

			await visit.chooseFile("src/retry.ts");

			expect(visit.version?.commit).toBe(MIDDLE.commit);
			expect(visit.canGoBack).toBe(false);
		});

		describe("when the reader reads a version", () => {
			it("is a visit Back returns from", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				await visit.show(MIDDLE);
				await visit.chooseFile("README.md");

				await visit.back();

				expect(visit.file).toEqual(RETRY);
				expect(visit.version?.commit).toBe(MIDDLE.commit);
				expect(visit.canGoForward).toBe(true);
			});

			it("keeps the way back to the version read", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				await visit.showLastChange(creditTo(MIDDLE, 12));

				await visit.chooseFile("README.md");

				expect(visit.followedFrom).toEqual({
					commit: MIDDLE.commit,
					path: "src/retry.ts",
					line: 12,
				});
			});
		});

		describe("when the reader reads the diff they came from", () => {
			it("lists again on Back to diff the history listed before", async () => {
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				await visit.chooseFile("README.md");

				await visit.backToDiff();

				expect(visit.file).toEqual(RETRY);
				expect(visit.version).toBeNull();
			});
		});

		describe("when the chosen file's history cannot be read", () => {
			it("keeps the version read", async () => {
				histories.failOn(README_AT_TIP, "object not found");
				const visit = new FileHistoryVisit({ histories });
				await visit.open(RETRY);
				await visit.show(MIDDLE);

				await visit.chooseFile("README.md");

				expect(visit.version?.commit).toBe(MIDDLE.commit);
			});
		});
	});

	describe("backToFollowedFrom", () => {
		async function following(): Promise<FileHistoryVisit> {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");
			await visit.follow();
			return visit;
		}

		it("lists again the history followed from, at the version read there", async () => {
			const visit = await following();
			await visit.older();

			await visit.backToFollowedFrom();

			expect(visit.file).toEqual(RETRY);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.version).toEqual(THE_IMPLEMENTATION_AT_TIP);
		});

		it("takes the way back away once the reader takes it", async () => {
			const visit = await following();

			await visit.backToFollowedFrom();

			expect(visit.followedFrom).toBeNull();
		});

		it("is a visit Back returns from", async () => {
			const visit = await following();
			await visit.backToFollowedFrom();

			await visit.back();

			expect(visit.file).toEqual(RETRY_TEST);
			expect(visit.version?.path).toBe("src/retry.test.ts");
			expect(visit.followedFrom).toEqual(THE_IMPLEMENTATION_AT_TIP);
		});

		it("is forgotten once the reader opens another file's history", async () => {
			const visit = await following();

			await visit.open(BACKOFF);

			expect(visit.followedFrom).toBeNull();
		});

		it("is forgotten once the reader is back on the diff", async () => {
			const visit = await following();

			await visit.backToDiff();

			expect(visit.followedFrom).toBeNull();
		});

		it("comes back with the history the reader left", async () => {
			const visit = await following();
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.followedFrom).toEqual(THE_IMPLEMENTATION_AT_TIP);
		});
	});

	describe("showsListedFile", () => {
		it("holds while the reader reads a version of the file the history lists", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.show(MIDDLE);

			expect(visit.showsListedFile).toBe(true);
		});

		it("does not hold while the reader reads another file the commit changed", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(visit.showsListedFile).toBe(false);
		});

		it("holds while the history of the file followed is read", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");
			histories.hold();

			void visit.follow();

			expect(visit.showsListedFile).toBe(true);
		});

		it("does not hold while the reader reads the diff they came from", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.open(RETRY);

			expect(visit.showsListedFile).toBe(false);
		});
	});

	describe("showLastChange", () => {
		it("shows the commit that last changed the line, at that line", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.showLastChange(creditTo(MIDDLE, 12));

			expect(visit.version).toEqual({
				commit: MIDDLE.commit,
				path: "src/retry.ts",
				line: 12,
			});
		});

		it("lists the file's history from that commit", async () => {
			histories.seed(EARLIER, [MIDDLE, OLDEST]);
			const visit = new FileHistoryVisit({ histories });

			await visit.showLastChange(creditTo(MIDDLE, 12));

			expect(visit.file).toEqual(EARLIER);
			expect(visit.chosen).toBe(0);
		});

		it("keeps a listed history that holds the commit", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			await visit.showLastChange(creditTo(MIDDLE, 12));

			expect(visit.file).toEqual(RETRY);
			expect(visit.chosen).toBe(1);
		});
	});

	describe("showBeforeChange", () => {
		const PARENT_OF_TIP = {
			commit: "fade000000000000000000000000000000000000",
			path: "src/retry.ts",
		};
		const FOUR_LINES_FOR_TWO = [hunkOf("@@ -3,2 +3,4 @@")];

		beforeEach(() => {
			_resetToasts();
			histories.seed(PARENT_OF_TIP, [MIDDLE, OLDEST]);
			histories.seedHunks(PARENT_OF_TIP.commit, RETRY, FOUR_LINES_FOR_TWO);
		});

		it("shows the version before the change, at the line there", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.showBeforeChange(creditTo(NEWEST, 9, PARENT_OF_TIP));

			expect(visit.version).toEqual({
				commit: MIDDLE.commit,
				path: "src/retry.ts",
				line: 7,
			});
		});

		it("follows the file to the path it had before a rename", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.showBeforeChange(creditTo(RENAME, 9, PARENT_OF_TIP));

			expect(visit.version?.path).toBe("src/retry.ts");
		});

		it("lists the file's history from the version before", async () => {
			const visit = new FileHistoryVisit({ histories });

			await visit.showBeforeChange(creditTo(NEWEST, 9, PARENT_OF_TIP));

			expect(visit.file).toEqual(PARENT_OF_TIP);
			expect(visit.changes).toEqual([MIDDLE, OLDEST]);
			expect(visit.chosen).toBe(0);
		});

		it("keeps a listed history that holds the version before", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);

			await visit.showBeforeChange(creditTo(NEWEST, 9, PARENT_OF_TIP));

			expect(visit.file).toEqual(RETRY);
			expect(visit.chosen).toBe(1);
		});

		it("is a visit Back returns from", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);
			await visit.showBeforeChange(creditTo(NEWEST, 9, PARENT_OF_TIP));

			await visit.back();

			expect(visit.version).toEqual({
				commit: NEWEST.commit,
				path: "src/retry.ts",
				line: null,
			});
		});

		it("stays where it is for a change with no version before it", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(OLDEST);

			await visit.showBeforeChange(creditTo(OLDEST, 9));

			expect(visit.version?.commit).toBe(OLDEST.commit);
			expect(visit.canGoBack).toBe(false);
		});

		it("drops the answer once the reader moves on", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			histories.hold();
			const reading = visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
			);

			visit.show(OLDEST);
			histories.release();
			await reading;

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("drops the answer to an earlier ask once the reader asks again", async () => {
			const parentOfMiddle = {
				...PARENT_OF_TIP,
				commit: "0dd0000000000000000000000000000000000000",
			};
			histories.seed(parentOfMiddle, [OLDEST]);
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			histories.hold();
			const first = visit.showBeforeChange(creditTo(NEWEST, 9, PARENT_OF_TIP));
			const second = visit.showBeforeChange(
				creditTo(MIDDLE, 4, parentOfMiddle),
			);

			histories.release();
			await Promise.all([first, second]);

			expect(visit.version?.commit).toBe(OLDEST.commit);
			expect(visit.canGoBack).toBe(false);
		});

		it("says nothing of a failed read the reader moved on from", async () => {
			histories.failOn(PARENT_OF_TIP, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			histories.hold();
			const reading = visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
			);

			visit.show(OLDEST);
			histories.release();
			await reading;

			expect(toasts.items).toEqual([]);
		});

		it("says why where the version before cannot be read", async () => {
			histories.failOn(PARENT_OF_TIP, "git exited with status 128");
			const visit = new FileHistoryVisit({ histories });

			await visit.showBeforeChange(creditTo(NEWEST, 9, PARENT_OF_TIP));

			expect(toasts.items).toEqual([
				expect.objectContaining({
					message: "git exited with status 128",
					kind: "error",
				}),
			]);
		});
	});

	describe("back", () => {
		it("returns to the version shown before", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);
			visit.show(OLDEST);

			await visit.back();

			expect(visit.version?.commit).toBe(NEWEST.commit);
		});

		it("lists again the history the reader was in", async () => {
			histories.seed(EARLIER, [MIDDLE, OLDEST]);
			const visit = new FileHistoryVisit({ histories });
			await visit.open(BACKOFF);
			visit.show(RENAME);
			await visit.showLastChange(creditTo(MIDDLE, 12));

			await visit.back();

			expect(visit.file).toEqual(BACKOFF);
			expect(visit.changes).toEqual([RENAME]);
		});

		it("has nowhere to go from the first version", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);

			visit.show(NEWEST);

			expect(visit.canGoBack).toBe(false);
		});
	});

	describe("forward", () => {
		it("goes again to the version the reader came back from", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);
			visit.show(OLDEST);
			await visit.back();

			await visit.forward();

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("forgets where it could go once the reader chooses another version", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);
			visit.show(OLDEST);
			await visit.back();

			visit.show(MIDDLE);

			expect(visit.canGoForward).toBe(false);
		});
	});

	describe("backToDiff", () => {
		it("shows the diff again and forgets the versions read", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);
			visit.show(OLDEST);

			await visit.backToDiff();

			expect(visit.version).toBeNull();
			expect(visit.canGoBack).toBe(false);
		});

		it("closes a history the visit opened", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.showLastChange(creditTo(NEWEST, 3));

			await visit.backToDiff();

			expect(visit.file).toBeNull();
		});

		it("lists again the history the reader opened before the visit", async () => {
			histories.seed(EARLIER, [MIDDLE, OLDEST]);
			const visit = new FileHistoryVisit({ histories });
			await visit.open(BACKOFF);
			await visit.showLastChange(creditTo(MIDDLE, 12));

			await visit.backToDiff();

			expect(visit.file).toEqual(BACKOFF);
			expect(visit.changes).toEqual([RENAME]);
		});
	});

	describe("leave", () => {
		it("closes the history while the reader looks at a commit elsewhere", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(MIDDLE);

			visit.leave(NOTHING_TO_REOPEN);

			expect(visit.file).toBeNull();
			expect(visit.version).toBeNull();
			expect(visit.left).toEqual(RETRY);
		});

		it("has nothing to return to from a closed history", () => {
			const visit = new FileHistoryVisit({ histories });

			visit.leave(NOTHING_TO_REOPEN);

			expect(visit.left).toBeNull();
		});

		it("forgets the history left once the reader opens another", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.open(BACKOFF);

			expect(visit.left).toBeNull();
		});
	});

	describe("returnToHistory", () => {
		it("brings back the history, the version and the versions read before it", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.show(NEWEST);
			visit.show(MIDDLE);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.file).toEqual(RETRY);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.version?.commit).toBe(MIDDLE.commit);
			expect(visit.canGoBack).toBe(true);
			expect(visit.left).toBeNull();
		});

		it("brings back the trace of the characters the history lists", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY_CHARACTERS);
			visit.leave(NOTHING_TO_REOPEN);
			histories.reset();

			await visit.returnToHistory();

			expect(visit.trace).toEqual(TRACE);
		});

		it("takes the way back away as soon as the reader takes it", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			const reopening = Promise.withResolvers<void>();
			visit.leave(() => reopening.promise);

			void visit.returnToHistory();

			expect(visit.left).toBeNull();
		});

		it("brings the history back over what it lay over, once that is open again", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			const reopening = Promise.withResolvers<void>();
			visit.leave(() => reopening.promise);
			const returning = visit.returnToHistory();
			const beforeReopened = visit.file;

			reopening.resolve();
			await returning;

			expect(beforeReopened).toBeNull();
			expect(visit.file).toEqual(RETRY);
		});

		it("keeps the older pages the reader had read", async () => {
			histories.pageSize = 2;
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			await visit.loadOlder();
			visit.leave(NOTHING_TO_REOPEN);
			histories.reset();

			await visit.returnToHistory();

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.more).toBe(false);
		});

		it("reads again a history the reader left before it was read", async () => {
			const visit = new FileHistoryVisit({ histories });
			void visit.open(RETRY);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.status.status).toBe("ready");
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("does nothing once the reader dropped the way back", async () => {
			const visit = new FileHistoryVisit({ histories });
			await visit.open(RETRY);
			visit.leave(NOTHING_TO_REOPEN);
			visit.dropReturn();

			await visit.returnToHistory();

			expect(visit.file).toBeNull();
			expect(visit.left).toBeNull();
		});
	});

	it("closes the history and the version the reader was reading", async () => {
		const visit = new FileHistoryVisit({ histories });
		await visit.open(RETRY);
		visit.show(NEWEST);

		visit.close();

		expect(visit.file).toBeNull();
		expect(visit.version).toBeNull();
	});
});
