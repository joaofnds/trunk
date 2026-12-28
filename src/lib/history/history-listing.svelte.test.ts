import { beforeEach, describe, expect, it } from "vitest";
import type { FakeFileHistories } from "../../__tests__/helpers/history/fake-file-histories.js";
import {
	BACKOFF,
	EARLIER,
	LINES_CUT,
	LINES_JOINED,
	LINES_WRITTEN,
	MIDDLE,
	NEWEST,
	OLDEST,
	RENAME,
	RETRY,
	RETRY_LINES,
	retryHistories,
} from "../../__tests__/helpers/history/retry-histories.js";
import { HistoryListing } from "./history-listing.svelte.js";

describe(HistoryListing, () => {
	let histories: FakeFileHistories;

	beforeEach(() => {
		histories = retryHistories();
	});

	it("lists the changes to a run of the file's lines from its commit back", async () => {
		const listing = new HistoryListing(histories);

		await listing.list(RETRY_LINES);

		expect(listing.scope).toEqual(RETRY_LINES);
		expect(listing.changes).toEqual([LINES_WRITTEN, LINES_CUT, LINES_JOINED]);
	});

	it("lists the file's changes from its commit back", async () => {
		const listing = new HistoryListing(histories);

		await listing.list(RETRY);

		expect(listing.scope).toEqual(RETRY);
		expect(listing.status).toEqual({ status: "ready" });
		expect(listing.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
	});

	it("is loading while another file's history is read", async () => {
		const listing = new HistoryListing(histories);
		await listing.list(RETRY);
		histories.hold();

		void listing.list(BACKOFF);

		expect(listing.status).toEqual({ status: "loading" });
		expect(listing.changes).toEqual([]);
	});

	it("reads older changes after the ones listed", async () => {
		histories.pageSize = 2;
		const listing = new HistoryListing(histories);
		await listing.list(RETRY);

		await listing.loadOlder();

		expect(listing.changes).toEqual([NEWEST, MIDDLE, OLDEST]);
		expect(listing.more).toBe(false);
	});

	it("says older changes follow a page that does not reach the first one", async () => {
		histories.pageSize = 2;
		const listing = new HistoryListing(histories);

		await listing.list(RETRY);

		expect(listing.more).toBe(true);
	});

	it("drops the history of a file the reader moved on from", async () => {
		const listing = new HistoryListing(histories);
		histories.hold();
		const left = listing.list(RETRY);
		const opened = listing.list(BACKOFF);

		histories.releaseLatestFirst();
		await Promise.all([left, opened]);

		expect(listing.scope).toEqual(BACKOFF);
		expect(listing.changes).toEqual([RENAME]);
	});

	it("reads older changes of a file opened while another's were read", async () => {
		histories.pageSize = 1;
		histories.seed(EARLIER, [MIDDLE, OLDEST]);
		const listing = new HistoryListing(histories);
		await listing.list(RETRY);
		histories.hold();
		const olderOfLeft = listing.loadOlder();
		const opened = listing.list(EARLIER);
		histories.releaseLatest();
		await opened;

		void listing.loadOlder();

		expect(histories.asked.at(-1)).toEqual({ file: EARLIER, skip: 1 });
		histories.release();
		await olderOfLeft;
	});

	it("reads a list again down to the older changes read meanwhile", async () => {
		histories.pageSize = 1;
		histories.seed(EARLIER, [MIDDLE, OLDEST]);
		const listing = new HistoryListing(histories);
		await listing.list(RETRY);
		histories.hold();
		const older = listing.loadOlder();
		const again = listing.readAgain(EARLIER);
		histories.release();
		await older;

		const listed = await again;

		expect(listed.changes).toEqual([MIDDLE, OLDEST]);
	});

	describe("lists", () => {
		it("the file whose history it opened", async () => {
			const listing = new HistoryListing(histories);

			await listing.list(RETRY);

			expect(listing.lists(RETRY)).toBe(true);
		});

		it("no other file, nor the same file from another commit", async () => {
			const listing = new HistoryListing(histories);

			await listing.list(RETRY);

			expect(listing.lists(BACKOFF)).toBe(false);
			expect(listing.lists(EARLIER)).toBe(false);
		});

		it("not the whole file while it lists a run of its lines", async () => {
			const listing = new HistoryListing(histories);

			await listing.list(RETRY_LINES);

			expect(listing.lists(RETRY)).toBe(false);
			expect(listing.lists(RETRY_LINES)).toBe(true);
		});

		it("no other run of the file's lines, starting or ending elsewhere", async () => {
			const listing = new HistoryListing(histories);

			await listing.list(RETRY_LINES);

			expect(listing.lists({ ...RETRY, lines: { first: 11, last: 13 } })).toBe(
				false,
			);
			expect(listing.lists({ ...RETRY, lines: { first: 12, last: 14 } })).toBe(
				false,
			);
		});

		it("no file once cleared", async () => {
			const listing = new HistoryListing(histories);
			await listing.list(RETRY);

			listing.clear();

			expect(listing.lists(RETRY)).toBe(false);
		});
	});

	describe("when the history cannot be read", () => {
		it("says why", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const listing = new HistoryListing(histories);

			await listing.list(RETRY);

			expect(listing.status).toEqual({
				status: "failed",
				message: "git exited with status 128",
			});
		});

		it("reads it again when listed again", async () => {
			histories.failOn(RETRY, "git exited with status 128");
			const listing = new HistoryListing(histories);
			await listing.list(RETRY);
			histories.reset();
			histories.seed(RETRY, [NEWEST]);

			await listing.list(RETRY);

			expect(listing.changes).toEqual([NEWEST]);
		});
	});
});
