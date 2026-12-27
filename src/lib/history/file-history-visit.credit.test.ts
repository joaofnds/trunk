import { beforeEach, describe, expect, it } from "vitest";
import type { FakeFileHistories } from "../../__tests__/helpers/history/fake-file-histories.js";
import { pressTo } from "../../__tests__/helpers/history/press-to.js";
import {
	BACKOFF,
	COMMIT_DIFF,
	creditTo,
	MIDDLE,
	NEWEST,
	OLDEST,
	RENAME,
	RETRY,
	retryHistories,
	SHOWN_AT_TIP,
	visitFrom,
} from "../../__tests__/helpers/history/retry-histories.js";
import { hunkOf } from "../../__tests__/helpers/hunk-of.js";
import { pathKey } from "../files/file-status.js";
import { toasts } from "../toast.svelte.js";
import { FileHistoryVisit } from "./file-history-visit.svelte.js";

describe(FileHistoryVisit, () => {
	describe("the change to a credited line", () => {
		let histories: FakeFileHistories;

		beforeEach(() => {
			histories = retryHistories();
		});

		describe("showLastChange", () => {
			it("shows the commit that last changed the line, at that line", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

				expect(visit.version).toEqual({
					commit: MIDDLE.commit,
					path: pathKey("src/retry.ts"),
					line: 12,
				});
			});

			it("lists the history of the file the reader was on, with the commit chosen in it", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

				expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
				expect(visit.chosen).toBe(1);
			});

			it("reads older changes until it lists the commit", async () => {
				histories.pageSize = 1;
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showLastChange(creditTo(OLDEST, 12), SHOWN_AT_TIP);

				expect(visit.chosen).toBe(2);
			});

			it("lists the file a line was copied from, where the reader's file never held the commit", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showLastChange(creditTo(RENAME, 3), {
					...SHOWN_AT_TIP,
					path: pathKey("src/other.ts"),
				});

				expect(visit.file).toEqual(BACKOFF);
				expect(visit.chosen).toBe(0);
			});

			it("shows no press over the file a line was copied from", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showLastChange(creditTo(RENAME, 3), {
					...SHOWN_AT_TIP,
					path: pathKey("src/other.ts"),
				});

				expect(visit.pressed).toBeNull();
			});

			it("keeps a listed history that holds the commit", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				await visit.showLastChange(creditTo(MIDDLE, 12), SHOWN_AT_TIP);

				expect(visit.file).toEqual(RETRY);
				expect(visit.chosen).toBe(1);
			});
		});

		describe("showBeforeChange", () => {
			const PARENT_OF_TIP = {
				commit: "fade000000000000000000000000000000000000",
				path: pathKey("src/retry.ts"),
			};
			const FOUR_LINES_FOR_TWO = [hunkOf("@@ -3,2 +3,4 @@")];

			beforeEach(() => {
				histories.seed(PARENT_OF_TIP, [MIDDLE, OLDEST]);
				histories.seedHunks(PARENT_OF_TIP.commit, RETRY, FOUR_LINES_FOR_TWO);
			});

			it("shows the version before the change, at the line there", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showBeforeChange(
					creditTo(NEWEST, 9, PARENT_OF_TIP),
					SHOWN_AT_TIP,
				);

				expect(visit.version).toEqual({
					commit: MIDDLE.commit,
					path: pathKey("src/retry.ts"),
					line: 7,
				});
			});

			it("follows the file to the path it had before a rename", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showBeforeChange(
					creditTo(RENAME, 9, PARENT_OF_TIP),
					SHOWN_AT_TIP,
				);

				expect(visit.version?.path).toBe("src/retry.ts");
			});

			it("lists the same history as the change itself, one version further down", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.showBeforeChange(
					creditTo(NEWEST, 9, PARENT_OF_TIP),
					SHOWN_AT_TIP,
				);

				expect(visit.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
				expect(visit.chosen).toBe(1);
			});

			it("keeps a listed history that holds the version before", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(NEWEST);

				await visit.showBeforeChange(
					creditTo(NEWEST, 9, PARENT_OF_TIP),
					SHOWN_AT_TIP,
				);

				expect(visit.file).toEqual(RETRY);
				expect(visit.chosen).toBe(1);
			});

			it("stays where it is for a change with no version before it", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(OLDEST);

				await visit.showBeforeChange(creditTo(OLDEST, 9), SHOWN_AT_TIP);

				expect(visit.version?.commit).toBe(OLDEST.commit);
			});

			it("drops the answer once the reader moves on", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				histories.hold();
				const reading = visit.showBeforeChange(
					creditTo(NEWEST, 9, PARENT_OF_TIP),
					SHOWN_AT_TIP,
				);

				void visit.show(OLDEST);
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
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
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
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				histories.hold();
				const reading = visit.showBeforeChange(
					creditTo(NEWEST, 9, PARENT_OF_TIP),
					SHOWN_AT_TIP,
				);

				void visit.show(OLDEST);
				histories.release();
				await reading;

				expect(toasts.items).toEqual([]);
			});

			it("says why where the version before cannot be read", async () => {
				histories.failOn(PARENT_OF_TIP, "git exited with status 128");
				const visit = visitFrom(histories, COMMIT_DIFF);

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
	});
});
