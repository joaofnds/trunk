import { beforeEach, describe, expect, it } from "vitest";
import type { FakeFileHistories } from "../../__tests__/helpers/history/fake-file-histories.js";
import { pressTo } from "../../__tests__/helpers/history/press-to.js";
import {
	COMMIT_DIFF,
	creditTo,
	FILES_AT_TIP,
	FILES_EARLIER,
	LINES_CUT,
	LINES_JOINED,
	LINES_WRITTEN,
	MIDDLE,
	NEWEST,
	OLDEST,
	RETRY,
	RETRY_LINES,
	RETRY_TEST,
	readingTheTest,
	retryHistories,
	SHOWN_AT_TIP,
	TEST_ADDED,
	TEST_NEWEST,
	TIP,
	visitFrom,
} from "../../__tests__/helpers/history/retry-histories.js";
import { pathKey } from "../files/file-status.js";
import { FileHistoryVisit } from "./file-history-visit.svelte.js";

describe(FileHistoryVisit, () => {
	describe("the versions of a file's history", () => {
		let histories: FakeFileHistories;

		beforeEach(() => {
			histories = retryHistories();
		});

		describe("show", () => {
			it("shows the version the reader chose, from its top", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				void visit.show(MIDDLE);

				expect(visit.version).toEqual({
					commit: MIDDLE.commit,
					path: pathKey("src/retry.ts"),
					line: null,
				});
				expect(visit.chosen).toBe(1);
			});

			describe("when the history follows a run of lines", () => {
				it("shows the version at the first line the change wrote", async () => {
					const visit = visitFrom(histories, COMMIT_DIFF);
					await visit.press(pressTo(histories, RETRY_LINES));

					void visit.show(LINES_WRITTEN);

					expect(visit.version?.line).toBe(13);
				});

				it("shows the version at the first of the lines where the change wrote none of them", async () => {
					const visit = visitFrom(histories, COMMIT_DIFF);
					await visit.press(pressTo(histories, RETRY_LINES));

					void visit.show(LINES_CUT);

					expect(visit.version?.line).toBe(14);
				});

				it("shows a merge that changed the lines while joining from the file's top", async () => {
					const visit = visitFrom(histories, COMMIT_DIFF);
					await visit.press(pressTo(histories, RETRY_LINES));

					void visit.show(LINES_JOINED);

					expect(visit.version?.line).toBeNull();
				});
			});

			it("shows no version until the reader chooses one", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.press(pressTo(histories, RETRY));

				expect(visit.version).toBeNull();
			});
		});

		describe("older", () => {
			it("shows the change before the chosen one", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(NEWEST);

				await visit.older();

				expect(visit.version?.commit).toBe(MIDDLE.commit);
			});

			it("reads the next page to step past the last listed change", async () => {
				histories.pageSize = 2;
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(MIDDLE);

				await visit.older();

				expect(visit.version?.commit).toBe(OLDEST.commit);
			});

			it("stays at the change that added the file", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(OLDEST);

				await visit.older();

				expect(visit.version?.commit).toBe(OLDEST.commit);
			});
		});

		describe("newer", () => {
			it("shows the change after the chosen one", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(OLDEST);

				void visit.newer();

				expect(visit.version?.commit).toBe(MIDDLE.commit);
			});

			it("stays at the newest change", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				void visit.show(NEWEST);

				void visit.newer();

				expect(visit.version?.commit).toBe(NEWEST.commit);
			});
		});

		describe("changedFiles", () => {
			it("lists the files the commit of the version read changed", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				await visit.show(NEWEST);

				expect(visit.changedFiles).toEqual({
					status: "ready",
					files: FILES_AT_TIP,
				});
			});

			it("lists none while the reader reads the diff they came from", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.press(pressTo(histories, RETRY));

				expect(visit.changedFiles).toBeNull();
			});

			it("is loading while the commit's files are read", async () => {
				histories.holdFiles();
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				void visit.show(NEWEST);

				expect(visit.changedFiles).toEqual({ status: "loading" });
			});

			it("lists those of the commit the reader steps to", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.older();

				expect(visit.changedFiles).toEqual({
					status: "ready",
					files: FILES_EARLIER,
				});
			});

			it("drops the files of a commit the reader moved on from", async () => {
				histories.holdFiles();
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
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
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.showFile(pathKey("src/retry.test.ts"));

				expect(histories.askedFiles).toEqual([TIP]);
			});

			it("lists none once the reader is back on the diff", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.backToDiff();

				expect(visit.changedFiles).toBeNull();
			});

			describe("when they cannot be read", () => {
				it("says why", async () => {
					histories.failFilesOf(TIP, "object not found");
					const visit = visitFrom(histories, COMMIT_DIFF);
					await visit.press(pressTo(histories, RETRY));

					await visit.show(NEWEST);

					expect(visit.changedFiles).toEqual({
						status: "failed",
						message: "object not found",
					});
				});

				it("reads them again on retry", async () => {
					histories.failFilesOf(TIP, "object not found");
					const visit = visitFrom(histories, COMMIT_DIFF);
					await visit.press(pressTo(histories, RETRY));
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
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.showFile(pathKey("src/retry.test.ts"));

				expect(visit.version).toEqual({
					commit: TIP,
					path: pathKey("src/retry.test.ts"),
					line: null,
				});
			});

			it("keeps the history listed with the commit's version chosen", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.showFile(pathKey("src/retry.test.ts"));

				expect(visit.file).toEqual(RETRY);
				expect(visit.chosen).toBe(0);
			});

			it("steps back to the history's own file in an older version", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);
				await visit.showFile(pathKey("src/retry.test.ts"));

				await visit.older();

				expect(visit.version?.path).toBe("src/retry.ts");
			});

			it("shows nothing while the reader reads the diff they came from", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				await visit.showFile(pathKey("src/retry.test.ts"));

				expect(visit.version).toBeNull();
			});
		});

		describe("nextFile", () => {
			it("shows the file listed after the one shown", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.nextFile();

				expect(visit.version?.path).toBe("src/retry.test.ts");
			});

			it("stays at the last file", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);
				await visit.showFile(pathKey("src/retry.test.ts"));

				await visit.nextFile();

				expect(visit.version?.path).toBe("src/retry.test.ts");
			});
		});

		describe("previousFile", () => {
			it("shows the file listed before the one shown", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.previousFile();

				expect(visit.version?.path).toBe("docs/retry.md");
			});

			it("stays at the first file", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);
				await visit.showFile(pathKey("docs/retry.md"));

				await visit.previousFile();

				expect(visit.version?.path).toBe("docs/retry.md");
			});
		});

		describe("follow", () => {
			it("lists the history of the file shown", async () => {
				const visit = await readingTheTest(histories);

				await visit.follow();

				expect(visit.file).toEqual(RETRY_TEST);
				expect(visit.changes).toEqual([TEST_NEWEST, TEST_ADDED]);
			});

			it("keeps the version shown, chosen in the history it lists", async () => {
				const visit = await readingTheTest(histories);

				await visit.follow();

				expect(visit.version).toEqual({
					commit: TIP,
					path: pathKey("src/retry.test.ts"),
					line: null,
				});
				expect(visit.chosen).toBe(0);
			});

			it("lists another file of the commit shown, as that file", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.followFile(pathKey("src/retry.test.ts"));

				expect(visit.file).toEqual(RETRY_TEST);
				expect(visit.version).toEqual({
					commit: TIP,
					path: pathKey("src/retry.test.ts"),
					line: null,
				});
			});

			it("lists the file chosen while the press before it is still unanswered", async () => {
				histories.hold();
				const visit = visitFrom(histories, COMMIT_DIFF);
				const first = visit.showLastChange(creditTo(NEWEST, 12), SHOWN_AT_TIP);
				const second = visit.followFile(pathKey("src/retry.test.ts"));

				histories.release();
				await Promise.all([first, second]);

				expect(visit.file).toEqual(RETRY_TEST);
			});

			it("lets the reader step through the followed history", async () => {
				const visit = await readingTheTest(histories);
				await visit.follow();

				await visit.older();

				expect(visit.version?.commit).toBe(TEST_ADDED.commit);
			});

			it("leaves the history alone while it shows the file it lists", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.follow();

				expect(visit.file).toEqual(RETRY);
			});

			it("leaves the history alone while the reader reads the diff they came from", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				await visit.follow();

				expect(visit.file).toEqual(RETRY);
			});
		});

		describe("showsListedFile", () => {
			it("holds while the reader reads a version of the file the history lists", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));

				await visit.show(MIDDLE);

				expect(visit.showsListedFile).toBe(true);
			});

			it("does not hold while the reader reads another file the commit changed", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);

				await visit.showFile(pathKey("src/retry.test.ts"));

				expect(visit.showsListedFile).toBe(false);
			});

			it("holds while the history of the file followed is read", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);
				await visit.press(pressTo(histories, RETRY));
				await visit.show(NEWEST);
				await visit.showFile(pathKey("src/retry.test.ts"));
				histories.hold();

				void visit.follow();

				expect(visit.showsListedFile).toBe(true);
			});

			it("does not hold while the reader reads the diff they came from", async () => {
				const visit = visitFrom(histories, COMMIT_DIFF);

				await visit.press(pressTo(histories, RETRY));

				expect(visit.showsListedFile).toBe(false);
			});
		});
	});
});
