import { beforeEach, describe, expect, it } from "vitest";
import type { FakeFileHistories } from "../__tests__/helpers/fake-file-histories.js";
import { pressTo } from "../__tests__/helpers/press-to.js";
import {
	BACKOFF,
	COMMIT_DIFF,
	creditTo,
	EARLIER,
	MIDDLE,
	NEWEST,
	NOTHING_TO_REOPEN,
	OLDEST,
	RENAME,
	RETRY,
	retryHistories,
	SHOWN_AT_TIP,
	TIP,
	visitFrom,
} from "../__tests__/helpers/retry-histories.js";
import { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { PressTarget } from "./history-press.svelte.js";
import type { ShownFile } from "./shown-file.js";

describe("leaving a file's history", () => {
	let histories: FakeFileHistories;

	beforeEach(() => {
		histories = retryHistories();
	});

	describe("backToDiff", () => {
		it("shows the diff again", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, RETRY));
			visit.show(NEWEST);
			visit.show(OLDEST);

			await visit.backToDiff();

			expect(visit.version).toBeNull();
		});

		it("closes a history the visit opened", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.showLastChange(creditTo(NEWEST, 3), SHOWN_AT_TIP);

			await visit.backToDiff();

			expect(visit.file).toBeNull();
		});

		it("lists again the history the reader opened before the visit", async () => {
			histories.seed(EARLIER, [MIDDLE, OLDEST]);
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, BACKOFF));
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
			const visit = visitFrom(histories, COMMIT_DIFF);

			await visit.press(pressFile(EARLIER_SHOWN));

			expect(visit.version).toBeNull();
			expect(visit.chosen).toBe(1);
		});

		it("is chosen past the first page", async () => {
			histories.pageSize = 1;
			const visit = visitFrom(histories, COMMIT_DIFF);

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
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressFile(EARLIER_SHOWN));
			await visit.show(OLDEST);

			await visit.backToDiff();

			expect(visit.chosen).toBe(1);
		});

		it("steps to the version below it", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressFile(EARLIER_SHOWN));

			await visit.older();

			expect(visit.version?.commit).toBe(OLDEST.commit);
		});

		it("is no commit's while the diff shows uncommitted work", async () => {
			const visit = visitFrom(histories, "retry.ts, unstaged");

			await visit.press(pressFile(LOCAL));

			expect(visit.onUncommitted).toBe(true);
			expect(visit.chosen).toBe(-1);
		});

		it("steps from uncommitted work to the newest version and back", async () => {
			const visit = visitFrom(histories, "retry.ts, unstaged");
			await visit.press(pressFile(LOCAL));

			await visit.older();
			const below = visit.version?.commit;
			await visit.newer();

			expect(below).toBe(TIP);
			expect(visit.onUncommitted).toBe(true);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("is offered no more once the history lists another file", async () => {
			const visit = visitFrom(histories, "retry.ts, unstaged");
			await visit.press(pressFile(LOCAL));
			await visit.show(NEWEST);

			await visit.followFile("src/retry.test.ts");

			expect(visit.fromUncommitted).toBe(false);
		});
	});

	describe("leave", () => {
		it("closes the history while the reader looks at a commit elsewhere", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, RETRY));
			void visit.show(MIDDLE);

			visit.leave(NOTHING_TO_REOPEN);

			expect(visit.shown).toBe(false);
			expect(visit.version).toBeNull();
			expect(visit.canReturn).toBe(true);
		});

		it("has nothing to return to from a closed history", () => {
			const visit = visitFrom(histories, COMMIT_DIFF);

			visit.leave(NOTHING_TO_REOPEN);

			expect(visit.canReturn).toBe(false);
		});

		it("forgets the history left once the reader presses for another", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, RETRY));
			visit.leave(NOTHING_TO_REOPEN);

			await visit.press({ kind: "file", shown: SHOWN_AT_TIP });

			expect(visit.canReturn).toBe(false);
		});
	});

	describe("returnToHistory", () => {
		it("brings back the history and the version", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, RETRY));
			void visit.show(MIDDLE);
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.file).toEqual(RETRY);
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.version?.commit).toBe(MIDDLE.commit);
			expect(visit.canReturn).toBe(false);
		});

		it("marks the change the diff makes again", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press({ kind: "file", shown: SHOWN_AT_TIP });
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.chosen).toBe(0);
		});

		it("brings the history back over what it lay over, once that is open again", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, RETRY));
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
			const visit = visitFrom(histories, COMMIT_DIFF);
			await visit.press(pressTo(histories, RETRY));
			await visit.loadOlder();
			visit.leave(NOTHING_TO_REOPEN);
			histories.reset();

			await visit.returnToHistory();

			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
			expect(visit.more).toBe(false);
		});

		it("reads again a history the reader left before it was read", async () => {
			const visit = visitFrom(histories, COMMIT_DIFF);
			void visit.press(pressTo(histories, RETRY));
			visit.leave(NOTHING_TO_REOPEN);

			await visit.returnToHistory();

			expect(visit.status?.status).toBe("ready");
			expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		});

		it("presses again on the way back to a press the reader left under way", async () => {
			histories.hold();
			const visit = visitFrom(histories, COMMIT_DIFF);
			const pressing = visit.press({ kind: "file", shown: SHOWN_AT_TIP });
			visit.leave(NOTHING_TO_REOPEN);
			histories.release();
			await pressing;

			await visit.returnToHistory();

			expect(visit.file).toEqual(RETRY);
		});
	});

	it("closes the history and the version the reader was reading", async () => {
		const visit = visitFrom(histories, COMMIT_DIFF);
		await visit.press(pressTo(histories, RETRY));
		visit.show(NEWEST);

		visit.close();

		expect(visit.file).toBeNull();
		expect(visit.version).toBeNull();
	});
});
