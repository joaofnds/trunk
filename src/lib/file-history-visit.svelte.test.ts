import { beforeEach, describe, expect, it } from "vitest";
import {
	aChangedFile,
	aFileChange,
	FakeFileHistories,
} from "../__tests__/helpers/fake-file-histories.js";
import { hunkOf } from "../__tests__/helpers/hunk-of.js";
import type {
	FileAtCommit,
	HistoryScope,
	Pressed,
	PressStart,
	PressStep,
} from "./file-history.js";
import {
	FileHistoryVisit,
	type PressTarget,
} from "./file-history-visit.svelte.js";
import type { LineAuthor } from "./line-author.js";
import type { ShownFile, ShownLines } from "./shown-file.js";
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

const NOTHING_TO_REOPEN = () => Promise.resolve();
const COMMIT_DIFF = "retry.ts in c0ffee0";
const SHOWN_AT_TIP: ShownFile = {
	side: { type: "commit", oid: TIP },
	path: "src/retry.ts",
};

describe("FileHistoryVisit", () => {
	const histories = new FakeFileHistories();

	/** A visit over a window that shows the diff named `diff`. */
	function visitFrom(diff: string | null): FileHistoryVisit {
		return new FileHistoryVisit({ histories, diff: () => diff });
	}

	beforeEach(() => {
		histories.reset();
		histories.seed(RETRY, [NEWEST, MIDDLE, OLDEST]);
		histories.seed(BACKOFF, [RENAME]);
		histories.seed(RETRY_TEST, [TEST_NEWEST, TEST_ADDED]);
		histories.seedFiles(TIP, FILES_AT_TIP);
		histories.seedFiles(MIDDLE.commit, FILES_EARLIER);
		histories.seedStarts(SHOWN_AT_TIP, [{ ...RETRY, change: TIP }]);
		histories.seedStarts({ ...SHOWN_AT_TIP, path: RETRY_TEST.path }, [
			{ ...RETRY_TEST, change: TIP },
		]);
		histories.seed(RETRY_LINES, [LINES_WRITTEN, LINES_CUT, LINES_JOINED]);
	});

	it("lists the changes to a run of the file's lines from its commit back", async () => {
		const visit = visitFrom(COMMIT_DIFF);

		await visit.open(RETRY_LINES);

		expect(visit.file).toEqual(RETRY_LINES);
		expect(visit.changes).toEqual([LINES_WRITTEN, LINES_CUT, LINES_JOINED]);
	});

	it("lists the file's changes from its commit back", async () => {
		const visit = visitFrom(COMMIT_DIFF);

		await visit.open(RETRY);

		expect(visit.file).toEqual(RETRY);
		expect(visit.status).toEqual({ status: "ready" });
		expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
	});

	it("is loading while another file's history is read", async () => {
		const visit = visitFrom(COMMIT_DIFF);
		await visit.open(RETRY);
		histories.hold();

		void visit.open(BACKOFF);

		expect(visit.status).toEqual({ status: "loading" });
		expect(visit.changes).toEqual([]);
	});

	it("reads older changes after the ones listed", async () => {
		histories.pageSize = 2;
		const visit = visitFrom(COMMIT_DIFF);
		await visit.open(RETRY);

		await visit.loadOlder();

		expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		expect(visit.more).toBe(false);
	});

	it("says older changes follow a page that does not reach the first one", async () => {
		histories.pageSize = 2;
		const visit = visitFrom(COMMIT_DIFF);

		await visit.open(RETRY);

		expect(visit.more).toBe(true);
	});

	it("drops the history of a file the reader moved on from", async () => {
		const visit = visitFrom(COMMIT_DIFF);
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
		const visit = visitFrom(COMMIT_DIFF);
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
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY);

			expect(visit.lists(RETRY)).toBe(true);
		});

		it("no other file, nor the same file from another commit", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY);

			expect(visit.lists(BACKOFF)).toBe(false);
			expect(visit.lists(EARLIER)).toBe(false);
		});

		it("not the whole file while it lists a run of its lines", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY_LINES);

			expect(visit.lists(RETRY)).toBe(false);
			expect(visit.lists(RETRY_LINES)).toBe(true);
		});

		it("no other run of the file's lines, starting or ending elsewhere", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY_LINES);

			expect(visit.lists({ ...RETRY, lines: { first: 11, last: 13 } })).toBe(
				false,
			);
			expect(visit.lists({ ...RETRY, lines: { first: 12, last: 14 } })).toBe(
				false,
			);
		});

		it("no file once closed", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			visit.close();

			expect(visit.lists(RETRY)).toBe(false);
		});
	});

	describe("when the history cannot be read", () => {
		it("says why", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY);

			expect(visit.status).toEqual({
				status: "failed",
				message: "git exited with status 128",
			});
		});

		it("reads it again on retry", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			histories.reset();
			histories.seed(RETRY, [NEWEST]);

			await visit.retry();

			expect(visit.changes).toEqual([NEWEST]);
		});
	});

	describe("show", () => {
		it("shows the version the reader chose, from its top", async () => {
			const visit = visitFrom(COMMIT_DIFF);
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
				const visit = visitFrom(COMMIT_DIFF);
				await visit.open(RETRY_LINES);

				visit.show(LINES_WRITTEN);

				expect(visit.version?.line).toBe(13);
			});

			it("shows the version at the first of the lines where the change wrote none of them", async () => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.open(RETRY_LINES);

				visit.show(LINES_CUT);

				expect(visit.version?.line).toBe(14);
			});

			it("shows a merge that changed the lines while joining from the file's top", async () => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.open(RETRY_LINES);

				visit.show(LINES_JOINED);

				expect(visit.version?.line).toBeNull();
			});
		});

		it("shows no version until the reader chooses one", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY);

			expect(visit.version).toBeNull();
			expect(visit.chosen).toBe(-1);
		});
	});

	describe("older", () => {
		it("shows the change before the chosen one", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(NEWEST);

			await visit.older();

			expect(visit.version?.commit).toBe(MIDDLE.commit);
		});

		it("reads the next page to step past the last listed change", async () => {
			histories.pageSize = 2;
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(MIDDLE);

			await visit.older();

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("stays at the change that added the file", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(OLDEST);

			await visit.older();

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});
	});

	describe("newer", () => {
		it("shows the change after the chosen one", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(OLDEST);

			visit.newer();

			expect(visit.version?.commit).toBe(MIDDLE.commit);
		});

		it("stays at the newest change", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(NEWEST);

			visit.newer();

			expect(visit.version?.commit).toBe(NEWEST.commit);
		});
	});

	describe("changedFiles", () => {
		it("lists the files the commit of the version read changed", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			await visit.show(NEWEST);

			expect(visit.changedFiles).toEqual({
				status: "ready",
				files: FILES_AT_TIP,
			});
		});

		it("lists none while the reader reads the diff they came from", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY);

			expect(visit.changedFiles).toBeNull();
		});

		it("is loading while the commit's files are read", async () => {
			histories.holdFiles();
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			void visit.show(NEWEST);

			expect(visit.changedFiles).toEqual({ status: "loading" });
		});

		it("lists those of the commit the reader steps to", async () => {
			const visit = visitFrom(COMMIT_DIFF);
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
			const visit = visitFrom(COMMIT_DIFF);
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
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(histories.askedFiles).toEqual([TIP]);
		});

		it("lists none once the reader is back on the diff", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.backToDiff();

			expect(visit.changedFiles).toBeNull();
		});

		describe("when they cannot be read", () => {
			it("says why", async () => {
				histories.failFilesOf(TIP, "object not found");
				const visit = visitFrom(COMMIT_DIFF);
				await visit.open(RETRY);

				await visit.show(NEWEST);

				expect(visit.changedFiles).toEqual({
					status: "failed",
					message: "object not found",
				});
			});

			it("reads them again on retry", async () => {
				histories.failFilesOf(TIP, "object not found");
				const visit = visitFrom(COMMIT_DIFF);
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
			const visit = visitFrom(COMMIT_DIFF);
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
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(visit.file).toEqual(RETRY);
			expect(visit.chosen).toBe(0);
		});

		it("steps back to the history's own file in an older version", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");

			await visit.older();

			expect(visit.version?.path).toBe("src/retry.ts");
		});

		it("shows nothing while the reader reads the diff they came from", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			await visit.showFile("src/retry.test.ts");

			expect(visit.version).toBeNull();
		});
	});

	describe("nextFile", () => {
		it("shows the file listed after the one shown", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.nextFile();

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});

		it("stays at the last file", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");

			await visit.nextFile();

			expect(visit.version?.path).toBe("src/retry.test.ts");
		});
	});

	describe("previousFile", () => {
		it("shows the file listed before the one shown", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.previousFile();

			expect(visit.version?.path).toBe("docs/retry.md");
		});

		it("stays at the first file", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("docs/retry.md");

			await visit.previousFile();

			expect(visit.version?.path).toBe("docs/retry.md");
		});
	});

	describe("follow", () => {
		async function readingTheTest(): Promise<FileHistoryVisit> {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");
			return visit;
		}

		it("lists the history of the file shown", async () => {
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

		it("lists another file of the commit shown, as that file", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.followFile("src/retry.test.ts");

			expect(visit.file).toEqual(RETRY_TEST);
			expect(visit.version).toEqual({
				commit: TIP,
				path: "src/retry.test.ts",
				line: null,
			});
		});

		it("lets the reader step through the followed history", async () => {
			const visit = await readingTheTest();
			await visit.follow();

			await visit.older();

			expect(visit.version?.commit).toBe(TEST_ADDED.commit);
		});

		it("leaves the history alone while it shows the file it lists", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.follow();

			expect(visit.file).toEqual(RETRY);
		});

		it("leaves the history alone while the reader reads the diff they came from", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			await visit.follow();

			expect(visit.file).toEqual(RETRY);
		});
	});

	describe("showsListedFile", () => {
		it("holds while the reader reads a version of the file the history lists", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			await visit.show(MIDDLE);

			expect(visit.showsListedFile).toBe(true);
		});

		it("does not hold while the reader reads another file the commit changed", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);

			await visit.showFile("src/retry.test.ts");

			expect(visit.showsListedFile).toBe(false);
		});

		it("holds while the history of the file followed is read", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.show(NEWEST);
			await visit.showFile("src/retry.test.ts");
			histories.hold();

			void visit.follow();

			expect(visit.showsListedFile).toBe(true);
		});

		it("does not hold while the reader reads the diff they came from", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.open(RETRY);

			expect(visit.showsListedFile).toBe(false);
		});
	});

	describe("showLastChange", () => {
		it("shows the commit that last changed the line, at that line", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

			expect(visit.version).toEqual({
				commit: MIDDLE.commit,
				path: "src/retry.ts",
				line: 12,
			});
		});

		it("lists the history of the file the reader was on, with the commit chosen in it", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.chosen).toBe(1);
		});

		it("reads older changes until it lists the commit", async () => {
			histories.pageSize = 1;
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showLastChange(creditTo(OLDEST, 12), SHOWN_AT_TIP);

			expect(visit.chosen).toBe(2);
		});

		it("lists the file a line was copied from, where the reader's file never held the commit", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showLastChange(creditTo(RENAME, 3), {
				...SHOWN_AT_TIP,
				path: "src/other.ts",
			});

			expect(visit.file).toEqual(BACKOFF);
			expect(visit.chosen).toBe(0);
		});

		it("keeps a listed history that holds the commit", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);

			await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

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
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);

			expect(visit.version).toEqual({
				commit: MIDDLE.commit,
				path: "src/retry.ts",
				line: 7,
			});
		});

		it("follows the file to the path it had before a rename", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showBeforeChange(
				creditTo(RENAME, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);

			expect(visit.version?.path).toBe("src/retry.ts");
		});

		it("lists the same history as the change itself, one version further down", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.chosen).toBe(1);
		});

		it("keeps a listed history that holds the version before", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(NEWEST);

			await visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);

			expect(visit.file).toEqual(RETRY);
			expect(visit.chosen).toBe(1);
		});

		it("stays where it is for a change with no version before it", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(OLDEST);

			await visit.showBeforeChange(creditTo(OLDEST, 9), SHOWN_AT_TIP);

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("drops the answer once the reader moves on", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			histories.hold();
			const reading = visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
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
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			histories.hold();
			const first = visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);
			const second = visit.showBeforeChange(
				creditTo(MIDDLE, 4, parentOfMiddle),
				SHOWN_AT_TIP,
			);

			histories.release();
			await Promise.all([first, second]);

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("says nothing of a failed read the reader moved on from", async () => {
			histories.failOn(PARENT_OF_TIP, "git exited with status 128");
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			histories.hold();
			const reading = visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);

			visit.show(OLDEST);
			histories.release();
			await reading;

			expect(toasts.items).toEqual([]);
		});

		it("says why where the version before cannot be read", async () => {
			histories.failOn(PARENT_OF_TIP, "git exited with status 128");
			const visit = visitFrom(COMMIT_DIFF);

			await visit.showBeforeChange(
				creditTo(NEWEST, 9, PARENT_OF_TIP),
				SHOWN_AT_TIP,
			);

			expect(toasts.items).toEqual([
				expect.objectContaining({
					message: "git exited with status 128",
					kind: "error",
				}),
			]);
		});
	});

	describe("backToDiff", () => {
		it("shows the diff again", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.show(NEWEST);
			visit.show(OLDEST);

			await visit.backToDiff();

			expect(visit.version).toBeNull();
		});

		it("closes a history the visit opened", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.showLastChange(creditTo(NEWEST, 3), SHOWN_AT_TIP);

			await visit.backToDiff();

			expect(visit.file).toBeNull();
		});

		it("lists again the history the reader opened before the visit", async () => {
			histories.seed(EARLIER, [MIDDLE, OLDEST]);
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(BACKOFF);
			await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

			await visit.backToDiff();

			expect(visit.file).toEqual(BACKOFF);
			expect(visit.changes).toEqual([RENAME]);
		});
	});

	describe("the change the diff on show makes", () => {
		const LOCAL: ShownFile = {
			side: { type: "workingTree" },
			path: "src/retry.ts",
		};
		const EARLIER_SHOWN: ShownFile = {
			...SHOWN_AT_TIP,
			side: { type: "commit", oid: MIDDLE.commit },
		};
		const pressFile = (shown: ShownFile): PressTarget => ({
			kind: "file",
			shown,
		});

		beforeEach(() => {
			histories.seedStarts(LOCAL, [{ ...RETRY, change: null }]);
			histories.seedStarts(EARLIER_SHOWN, [
				{ ...RETRY, change: MIDDLE.commit },
			]);
		});

		it("is chosen in the history pressed from it", async () => {
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(pressFile(EARLIER_SHOWN));

			expect(visit.version).toBeNull();
			expect(visit.chosen).toBe(1);
		});

		it("is chosen past the first page", async () => {
			histories.pageSize = 1;
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(pressFile(EARLIER_SHOWN));

			expect(visit.chosen).toBe(1);
		});

		it("is chosen no more once the window shows another diff", async () => {
			let diff = COMMIT_DIFF;
			const visit = new FileHistoryVisit({ histories, diff: () => diff });
			await visit.press(pressFile(EARLIER_SHOWN));

			diff = "another.ts";

			expect(visit.chosen).toBe(-1);
		});

		it("is chosen again back on the diff", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(pressFile(EARLIER_SHOWN));
			await visit.show(OLDEST);

			await visit.backToDiff();

			expect(visit.chosen).toBe(1);
		});

		it("steps to the version below it", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(pressFile(EARLIER_SHOWN));

			await visit.older();

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("is no commit's while the diff shows uncommitted work", async () => {
			const visit = visitFrom("retry.ts, unstaged");

			await visit.press(pressFile(LOCAL));

			expect(visit.onUncommitted).toBe(true);
			expect(visit.chosen).toBe(-1);
		});

		it("steps from uncommitted work to the newest version and back", async () => {
			const visit = visitFrom("retry.ts, unstaged");
			await visit.press(pressFile(LOCAL));

			await visit.older();
			const below = visit.version?.commit;
			await visit.newer();

			expect(below).toBe(TIP);
			expect(visit.onUncommitted).toBe(true);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("is offered no more once the history lists another file", async () => {
			const visit = visitFrom("retry.ts, unstaged");
			await visit.press(pressFile(LOCAL));
			await visit.show(NEWEST);

			await visit.followFile("src/retry.test.ts");

			expect(visit.fromUncommitted).toBe(false);
		});
	});

	describe("leave", () => {
		it("closes the history while the reader looks at a commit elsewhere", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			void visit.show(MIDDLE);

			visit.leave(NOTHING_TO_REOPEN);

			expect(visit.shown).toBe(false);
			expect(visit.version).toBeNull();
			expect(visit.canReturn).toBe(true);
		});

		it("has nothing to return to from a closed history", () => {
			const visit = visitFrom(COMMIT_DIFF);

			visit.leave(NOTHING_TO_REOPEN);

			expect(visit.canReturn).toBe(false);
		});

		it("forgets the history left once the reader presses for another", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.press({ kind: "file", shown: SHOWN_AT_TIP });

			expect(visit.canReturn).toBe(false);
		});
	});

	describe("returnToHistory", () => {
		it("brings back the history and the version", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			void visit.show(MIDDLE);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.file).toEqual(RETRY);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.version?.commit).toBe(MIDDLE.commit);
			expect(visit.canReturn).toBe(false);
		});

		it("marks the change the diff makes again", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press({ kind: "file", shown: SHOWN_AT_TIP });
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.chosen).toBe(0);
		});

		it("brings the history back over what it lay over, once that is open again", async () => {
			const visit = visitFrom(COMMIT_DIFF);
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
			const visit = visitFrom(COMMIT_DIFF);
			await visit.open(RETRY);
			await visit.loadOlder();
			visit.leave(NOTHING_TO_REOPEN);
			histories.reset();

			await visit.returnToHistory();

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.more).toBe(false);
		});

		it("reads again a history the reader left before it was read", async () => {
			const visit = visitFrom(COMMIT_DIFF);
			void visit.open(RETRY);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.status.status).toBe("ready");
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("presses again on the way back to a press the reader left under way", async () => {
			histories.hold();
			const visit = visitFrom(COMMIT_DIFF);
			const pressing = visit.press({ kind: "file", shown: SHOWN_AT_TIP });
			visit.leave(NOTHING_TO_REOPEN);
			histories.release();
			await pressing;

			await visit.returnToHistory();

			expect(visit.file).toEqual(RETRY);
		});
	});

	it("closes the history and the version the reader was reading", async () => {
		const visit = visitFrom(COMMIT_DIFF);
		await visit.open(RETRY);
		visit.show(NEWEST);

		visit.close();

		expect(visit.file).toBeNull();
		expect(visit.version).toBeNull();
	});

	describe("press", () => {
		const SHOWN: ShownLines = {
			side: { type: "workingTree" },
			path: "src/retry.ts",
			lines: { first: 12, last: 14 },
			shownId: null,
			ignoreWhitespace: false,
		};
		const LINES: PressTarget = { kind: "lines", shown: SHOWN };
		const UNSTAGED: PressStep = { change: "unstaged" };
		const AT_TIP: HistoryScope = {
			...RETRY,
			lines: { first: 12, last: 13 },
		};
		const AT_MERGED: HistoryScope = {
			commit: MIDDLE.commit,
			path: "src/retry.ts",
			lines: { first: 4, last: 6 },
		};

		/** The start a press reached that lists the history `scope`. */
		function startOf({ commit, path, lines }: HistoryScope): PressStart {
			return { commit, path, lines: lines ?? null };
		}

		/** A press that reached the histories `starts` list. */
		function pressedTo(
			starts: readonly HistoryScope[],
			steps: readonly PressStep[] = [UNSTAGED],
		): Pressed {
			return { status: "pressed", steps, starts: starts.map(startOf) };
		}

		it("lists the history of the lines below the changes they passed", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [LINES_WRITTEN]);
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(LINES);

			expect(visit.file).toEqual(AT_TIP);
			expect(visit.changes).toEqual([LINES_WRITTEN]);
			expect(visit.steps).toEqual([UNSTAGED]);
		});

		it("lists the whole file from a start only the place between two lines reached", async () => {
			histories.seedPress(SHOWN, pressedTo([RETRY]));
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(LINES);

			expect(visit.file).toEqual(RETRY);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("lists no history where a merge brought the lines from several commits", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP, AT_MERGED]));
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(LINES);

			expect(visit.shown).toBe(true);
			expect(visit.file).toBeNull();
			expect(histories.asked).toEqual([]);
		});

		it("lists only the changes the lines passed where no commit holds them", async () => {
			histories.seedPress(SHOWN, pressedTo([]));
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(LINES);

			expect(visit.shown).toBe(true);
			expect(visit.file).toBeNull();
			expect(visit.steps).toEqual([UNSTAGED]);
			expect(histories.asked).toEqual([]);
		});

		it("says why where no line of the file can be followed", async () => {
			histories.seedPress(SHOWN, { status: "refused", reason: "binary" });
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(LINES);

			expect(visit.pressed?.state).toEqual({
				status: "refused",
				reason: "binary",
			});
			expect(visit.shown).toBe(true);
		});

		it("says why the press failed", async () => {
			histories.failPress(SHOWN, "Following these lines ran past 30 seconds");
			const visit = visitFrom(COMMIT_DIFF);

			await visit.press(LINES);

			expect(visit.pressed?.state).toEqual({
				status: "failed",
				message: "Following these lines ran past 30 seconds",
			});
		});

		it("presses again on retry after a press that failed", async () => {
			histories.failPress(SHOWN, "Following these lines ran past 30 seconds");
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(LINES);
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));

			await visit.retry();

			expect(visit.file).toEqual(AT_TIP);
			expect(visit.steps).toEqual([UNSTAGED]);
		});

		it("is pressing until the press answers", async () => {
			histories.hold();
			const visit = visitFrom(COMMIT_DIFF);

			const pressing = visit.press(LINES);

			expect(visit.shown).toBe(true);
			expect(visit.pressed?.state).toEqual({ status: "pressing" });
			histories.release();
			await pressing;
		});

		it("drops a press under way once another history opens", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.hold();
			const visit = visitFrom(COMMIT_DIFF);
			const pressing = visit.press(LINES);
			const opening = visit.open(RETRY);

			histories.release();
			await Promise.all([pressing, opening]);

			expect(visit.file).toEqual(RETRY);
			expect(visit.pressed).toBeNull();
		});

		it("forgets the press once another history opens", async () => {
			histories.seedPress(SHOWN, pressedTo([]));
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(LINES);

			await visit.open(RETRY);

			expect(visit.presses(LINES)).toBe(false);
			expect(visit.steps).toEqual([]);
		});

		it("takes the whole file for what was pressed once it shows the last change to a line in it", async () => {
			histories.seedPress(SHOWN, pressedTo([]));
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(LINES);

			await visit.showLastChange(creditTo(NEWEST, 12), SHOWN_AT_TIP);

			expect(visit.presses({ kind: "file", shown: SHOWN_AT_TIP })).toBe(true);
		});

		it("drops a press the reader moved on from", async () => {
			const other: PressTarget = {
				kind: "lines",
				shown: { ...SHOWN, lines: { first: 40, last: 40 } },
			};
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seedPress(other.shown, pressedTo([RETRY], []));
			histories.hold();
			const visit = visitFrom(COMMIT_DIFF);
			const first = visit.press(LINES);
			const second = visit.press(other);

			histories.releaseLatestFirst();
			await Promise.all([first, second]);

			expect(visit.pressed?.target).toBe(other);
			expect(visit.file).toEqual(RETRY);
			expect(visit.steps).toEqual([]);
		});

		it("hides the changes the lines passed once it lists another file", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [LINES_WRITTEN]);
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(LINES);
			await visit.show(LINES_WRITTEN);

			await visit.followFile("src/retry.test.ts");

			expect(visit.steps).toEqual([]);
		});

		it("lists the pressed history again on the way back to the diff", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.seed(AT_TIP, [LINES_WRITTEN]);
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(LINES);
			await visit.show(LINES_WRITTEN);
			await visit.followFile("src/retry.test.ts");

			await visit.backToDiff();

			expect(visit.version).toBeNull();
			expect(visit.file).toEqual(AT_TIP);
			expect(visit.steps).toEqual([UNSTAGED]);
		});

		it("drops a failed press the reader moved on from", async () => {
			const other: PressTarget = { kind: "file", shown: SHOWN };
			histories.failPress(SHOWN, "git failed");
			histories.seedStarts(SHOWN, [{ ...RETRY, change: null }]);
			histories.hold();
			const visit = visitFrom(COMMIT_DIFF);
			const first = visit.press(LINES);
			const second = visit.press(other);

			histories.releaseLatestFirst();
			await Promise.all([first, second]);

			expect(visit.pressed?.state.status).toBe("pressed");
			expect(visit.file).toEqual(RETRY);
		});

		it("drops a press answered after the history closed", async () => {
			histories.seedPress(SHOWN, pressedTo([AT_TIP]));
			histories.hold();
			const visit = visitFrom(COMMIT_DIFF);
			const pressing = visit.press(LINES);
			visit.close();

			histories.release();
			await pressing;

			expect(visit.shown).toBe(false);
			expect(visit.file).toBeNull();
		});

		it("forgets the press once closed", async () => {
			histories.seedPress(SHOWN, pressedTo([]));
			const visit = visitFrom(COMMIT_DIFF);
			await visit.press(LINES);

			visit.close();

			expect(visit.shown).toBe(false);
			expect(visit.pressed).toBeNull();
		});

		describe("presses", () => {
			it("the lines it pressed", async () => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.press(LINES);

				expect(visit.presses({ kind: "lines", shown: { ...SHOWN } })).toBe(
					true,
				);
			});

			it.each<[string, PressTarget]>([
				[
					"another last line",
					{
						kind: "lines",
						shown: { ...SHOWN, lines: { first: 12, last: 15 } },
					},
				],
				[
					"another first line",
					{
						kind: "lines",
						shown: { ...SHOWN, lines: { first: 11, last: 14 } },
					},
				],
				[
					"another side",
					{ kind: "lines", shown: { ...SHOWN, side: { type: "index" } } },
				],
				[
					"another commit",
					{
						kind: "lines",
						shown: { ...SHOWN, side: { type: "commit", oid: TIP } },
					},
				],
				[
					"another version drawn",
					{ kind: "lines", shown: { ...SHOWN, shownId: "b".repeat(40) } },
				],
				[
					"whitespace ignored",
					{ kind: "lines", shown: { ...SHOWN, ignoreWhitespace: true } },
				],
				["the whole file", { kind: "file", shown: SHOWN }],
			])("not with %s", async (_, target) => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.press(LINES);

				expect(visit.presses(target)).toBe(false);
			});

			it("not lines read before the working tree changed", async () => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.press(LINES);

				visit.localWorkChanged();

				expect(visit.presses(LINES)).toBe(false);
			});

			it("the lines pressed again after the working tree changed", async () => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.press(LINES);
				visit.localWorkChanged();

				await visit.press(LINES);

				expect(visit.presses(LINES)).toBe(true);
			});

			it("a commit's lines after the working tree changed", async () => {
				const atTip: PressTarget = {
					kind: "lines",
					shown: { ...SHOWN, side: { type: "commit", oid: TIP } },
				};
				const visit = visitFrom(COMMIT_DIFF);
				await visit.press(atTip);

				visit.localWorkChanged();

				expect(visit.presses(atTip)).toBe(true);
			});

			it("not a commit's side after another commit's", async () => {
				const visit = visitFrom(COMMIT_DIFF);
				await visit.press({
					kind: "lines",
					shown: { ...SHOWN, side: { type: "commit", oid: MIDDLE.commit } },
				});

				expect(
					visit.presses({
						kind: "lines",
						shown: { ...SHOWN, side: { type: "commit", oid: TIP } },
					}),
				).toBe(false);
			});
		});

		describe("for a whole file", () => {
			const FILE: PressTarget = {
				kind: "file",
				shown: { side: { type: "index" }, path: "src/retry.ts" },
			};

			it("lists the file's history from where it starts", async () => {
				histories.seedStarts(FILE.shown, [{ ...RETRY, change: null }]);
				const visit = visitFrom(COMMIT_DIFF);

				await visit.press(FILE);

				expect(visit.file).toEqual(RETRY);
				expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
				expect(visit.steps).toEqual([]);
			});

			it("lists no history where a merge brought the file from several commits", async () => {
				histories.seedStarts(FILE.shown, [
					{ ...RETRY, change: null },
					{ ...EARLIER, change: null },
				]);
				const visit = visitFrom(COMMIT_DIFF);

				await visit.press(FILE);

				expect(visit.file).toBeNull();
				expect(histories.asked).toEqual([]);
			});

			it("lists nothing where nothing below the side was ever committed", async () => {
				const visit = visitFrom(COMMIT_DIFF);

				await visit.press(FILE);

				expect(visit.pressed?.state).toEqual({
					status: "pressed",
					steps: [],
					starts: [],
				});
				expect(visit.file).toBeNull();
			});

			it("says why it could not read where the file's history starts", async () => {
				histories.failStarts(FILE.shown, "");
				const visit = visitFrom(COMMIT_DIFF);

				await visit.press(FILE);

				expect(visit.pressed?.state).toEqual({
					status: "failed",
					message: "Could not read where the file's history starts",
				});
			});
		});
	});
});
