import { beforeEach, describe, expect, it } from "vitest";
import {
	AFTER_COMMIT,
	COMMITTED,
	commitTheEdit,
	EDITED,
	editedHistories,
} from "../../__tests__/helpers/history/edited-retry.js";
import {
	aFileChange,
	type FakeFileHistories,
} from "../../__tests__/helpers/history/fake-file-histories.js";
import { leaveHistory } from "../../__tests__/helpers/history/left-history.js";
import { recordLoggedErrors } from "../../__tests__/helpers/history/logged-errors.js";
import { pressedTo } from "../../__tests__/helpers/history/press-to.js";
import {
	LINES_WRITTEN,
	MIDDLE,
	NEWEST,
	OLDEST,
	RETRY,
	RETRY_LINES,
	SHOWN_AT_TIP,
	TEST_NEWEST,
	visitFrom,
} from "../../__tests__/helpers/history/retry-histories.js";
import type { ShownFile, ShownLines } from "../files/shown-file.js";
import { TrunkError } from "../trunk-error.js";
import { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { PressTarget } from "./history-press.svelte.js";

const DIFF = "retry.ts, unstaged";
const FILE: PressTarget = { kind: "file", shown: EDITED };
const EDITED_LINES: ShownLines = {
	...EDITED,
	lines: { first: 12, last: 14 },
	shownId: null,
	ignoreWhitespace: false,
};
const LINES: PressTarget = { kind: "lines", shown: EDITED_LINES };

describe(FileHistoryVisit, () => {
	describe("reading an open history again after the repository changed", () => {
		let histories: FakeFileHistories;

		beforeEach(() => {
			histories = editedHistories();
		});

		it("lists the commit made since", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);

			await visit.readAgain();

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
			expect(visit.file).toEqual(AFTER_COMMIT);
		});

		it("keeps the changes listed until the new ones are read", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);
			histories.hold();

			const reading = visit.readAgain();

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.status?.status).toBe("ready");
			histories.release();
			await reading;
		});

		it("lists as many changes as the reader had read", async () => {
			histories.pageSize = 2;
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			await visit.loadOlder();
			commitTheEdit(histories);

			await visit.readAgain();

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
			expect(visit.more).toBe(false);
		});

		it("reads no list again where the history starts from the same commit", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			histories.asked.length = 0;

			await visit.readAgain();

			expect(histories.asked).toEqual([]);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("lists the first commit of a file no commit held", async () => {
			histories.seedStarts(EDITED, []);
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);

			await visit.readAgain();

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
		});

		it("lists nothing once no commit holds the file", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			histories.seedStarts(EDITED, []);

			await visit.readAgain();

			expect(visit.shown).toBe(true);
			expect(visit.file).toBeNull();
		});

		it("stays the history of the file it was opened on", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);

			await visit.readAgain();

			expect(visit.presses(FILE)).toBe(true);
			expect(visit.fromUncommitted).toBe(true);
		});

		it("reads nothing for a commit's file, which never changes", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press({ kind: "file", shown: SHOWN_AT_TIP });
			histories.askedStarts.length = 0;

			await visit.readAgain();

			expect(histories.askedStarts).toEqual([]);
		});

		it("reads nothing while no history is open", async () => {
			const visit = visitFrom(histories, DIFF);

			await visit.readAgain();

			expect(histories.askedStarts).toEqual([]);
			expect(visit.shown).toBe(false);
		});

		it("lists a history that could not be read before", async () => {
			histories.failStarts(EDITED, "The repository is busy");
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);

			await visit.readAgain();

			expect(visit.pressed?.state.status).toBe("pressed");
			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
		});

		it("lists again a history whose list could not be read before", async () => {
			histories.failOn(RETRY, "The repository is busy");
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			histories.reset();
			histories.seedStarts(EDITED, [{ ...RETRY, change: null }]);
			histories.seed(RETRY, [NEWEST, MIDDLE, OLDEST]);

			await visit.readAgain();

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("keeps what is listed where it cannot be read again", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			histories.failStarts(EDITED, "The repository is busy");
			const logged = recordLoggedErrors();

			await visit.readAgain();

			expect(visit.pressed?.state.status).toBe("pressed");
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(logged).toEqual([
				[
					"Reading the open history again failed",
					new Error("The repository is busy"),
				],
			]);
		});

		it("waits for a press under way, which may have read what was there before", async () => {
			histories.hold();
			const visit = visitFrom(histories, DIFF);
			const pressing = visit.press(FILE);
			const reading = visit.readAgain();
			histories.release();
			await pressing;
			commitTheEdit(histories);

			await reading;

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
		});

		it("lists the commit made between two reads under way at once", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			histories.askedStarts.length = 0;
			histories.hold();
			const answeredLast = visit.readAgain();
			const answeredFirst = visit.readAgain();
			await expect.poll(() => histories.askedStarts).toHaveLength(2);
			histories.releaseLatest();
			await answeredFirst;
			commitTheEdit(histories);

			histories.release();
			await answeredLast;

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
		});

		it("asks nothing before a press under way is answered", async () => {
			histories.hold();
			const visit = visitFrom(histories, DIFF);
			const pressing = visit.press(FILE);

			const reading = visit.readAgain();

			expect(histories.askedStarts).toEqual([EDITED]);
			histories.release();
			await Promise.all([pressing, reading]);
		});

		it("leaves the history the reader opens meanwhile", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);
			histories.hold();
			const reading = visit.readAgain();
			const test: ShownFile = { ...SHOWN_AT_TIP, path: TEST_NEWEST.path };
			const pressing = visit.press({ kind: "file", shown: test });
			histories.releaseLatestFirst();

			await Promise.all([reading, pressing]);

			expect(visit.file?.path).toBe(TEST_NEWEST.path);
			expect(visit.presses(FILE)).toBe(false);
		});

		it("stays closed where the reader closes it meanwhile", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			commitTheEdit(histories);
			histories.hold();
			const reading = visit.readAgain();
			visit.close();
			histories.release();

			await reading;

			expect(visit.shown).toBe(false);
		});

		describe("while the reader reads a version", () => {
			it("keeps the version on show, chosen in the new list", async () => {
				const visit = visitFrom(histories, DIFF);
				await visit.press(FILE);
				await visit.show(MIDDLE);
				commitTheEdit(histories);

				await visit.readAgain();

				expect(visit.version?.commit).toBe(MIDDLE.commit);
				expect(visit.chosenChange).toEqual(MIDDLE);
			});

			it("leads back to the diff with the new list", async () => {
				const visit = visitFrom(histories, DIFF);
				await visit.press(FILE);
				await visit.show(MIDDLE);
				commitTheEdit(histories);
				await visit.readAgain();

				await visit.backToDiff();

				expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
				expect(visit.onUncommitted).toBe(true);
			});
		});

		it("leads back to the diff with no list to read", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			await visit.show(MIDDLE);
			commitTheEdit(histories);
			await visit.readAgain();
			histories.asked.length = 0;

			await visit.backToDiff();

			expect(histories.asked).toEqual([]);
		});

		it("lists what was committed while the reader followed another file", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			await visit.show(NEWEST);
			await visit.followFile(TEST_NEWEST.path);
			commitTheEdit(histories);

			await visit.backToDiff();

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
		});

		it("lists what was committed while the reader was elsewhere", async () => {
			const visit = visitFrom(histories, DIFF);
			await visit.press(FILE);
			const kept = leaveHistory(visit);
			commitTheEdit(histories);

			await visit.resume(kept);

			expect(visit.changes).toEqual([COMMITTED, NEWEST, MIDDLE, OLDEST]);
		});

		describe("a history of lines", () => {
			const LINES_AFTER = { ...AFTER_COMMIT, lines: { first: 12, last: 14 } };
			const LINES_COMMITTED = aFileChange(COMMITTED.commit, {
				lines: { number: 12, text: "const cap = 5000;", written: 1 },
			});

			beforeEach(() => {
				histories.seedPress(EDITED_LINES, pressedTo([RETRY_LINES]));
				histories.seed(LINES_AFTER, [LINES_COMMITTED, LINES_WRITTEN]);
			});

			it("lists the commit made of them since", async () => {
				const visit = visitFrom(histories, DIFF);
				await visit.press(LINES);
				histories.seedPress(EDITED_LINES, pressedTo([LINES_AFTER], []));

				await visit.readAgain();

				expect(visit.changes).toEqual([LINES_COMMITTED, LINES_WRITTEN]);
				expect(visit.steps).toEqual([]);
			});

			it("stays as it is once the lines are no longer the ones pressed", async () => {
				const visit = visitFrom(histories, DIFF);
				await visit.press(LINES);
				const listed = visit.changes;
				histories.failPress(
					EDITED_LINES,
					new TrunkError({
						code: "version_changed",
						message: "src/retry.ts changed since the view drew it.",
					}),
				);
				const logged = recordLoggedErrors();

				await visit.readAgain();

				expect(visit.pressed?.state.status).toBe("pressed");
				expect(visit.changes).toEqual(listed);
				expect(logged).toEqual([]);
			});

			it("stays as it is once no line of the file can be followed", async () => {
				const visit = visitFrom(histories, DIFF);
				await visit.press(LINES);
				const listed = visit.changes;
				histories.seedPress(EDITED_LINES, {
					status: "refused",
					reason: "binary",
				});

				await visit.readAgain();

				expect(visit.pressed?.state.status).toBe("pressed");
				expect(visit.changes).toEqual(listed);
			});
		});

		describe("taking the keys", () => {
			it("takes them for a list the reader opened", async () => {
				const visit = visitFrom(histories, DIFF);

				await visit.press(FILE);

				expect(visit.takesKeys).toBe(true);
			});

			it("leaves them where a list appears by itself", async () => {
				histories.seedStarts(EDITED, []);
				const visit = visitFrom(histories, DIFF);
				await visit.press(FILE);
				commitTheEdit(histories);

				await visit.readAgain();

				expect(visit.takesKeys).toBe(false);
			});
		});
	});
});
