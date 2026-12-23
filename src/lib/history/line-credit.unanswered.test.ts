import { beforeEach, describe, expect, it } from "vitest";
import {
	COMMIT_SIDES,
	CreditedReader,
} from "../../__tests__/helpers/credited-reader.js";
import {
	added,
	changedFile,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { LineCredit } from "./line-credit.svelte.js";

const file = changedFile([]);
const line = added("retry(2500)", 12);

describe(LineCredit, () => {
	let reader: CreditedReader;

	beforeEach(() => {
		reader = new CreditedReader();
	});

	it("reads nothing on a retry before the reader chooses a line", async () => {
		await reader.credit.retry();

		expect(reader.linesRead).toEqual([]);
	});

	describe("where no line of the file can be credited", () => {
		beforeEach(() => {
			reader.authors.refuse(COMMIT_SIDES.after, "filterDriver");
			return reader.credit.choose(file, line, "new");
		});

		it("says why", () => {
			expect(reader.credit.answer).toEqual({
				status: "refused",
				reason: "filterDriver",
			});
		});

		it("tells a screen reader why", () => {
			expect(reader.credit.news).toBe(
				"After, line 12. Git runs this file through a filter driver, such as Git LFS, that Trunk cannot run.",
			);
		});

		it("asks once, however often the reader returns to the line", async () => {
			await reader.credit.choose(file, line, "new");

			expect(reader.linesRead).toHaveLength(1);
		});

		it("opens nothing and does not ask again", () => {
			expect(reader.open()).toEqual([]);
			expect(reader.linesRead).toHaveLength(1);
		});
	});

	describe("when the read fails", () => {
		beforeEach(() => {
			reader.authors.failOn(12, "git blame timed out");
			return reader.credit.choose(file, line, "new");
		});

		it("says why", () => {
			expect(reader.credit.answer).toEqual({
				status: "failed",
				message: "git blame timed out",
				listRefused: false,
			});
		});

		it("reads the line again when the reader returns to it", async () => {
			await reader.credit.choose(file, line, "new");

			expect(reader.linesRead).toHaveLength(2);
		});

		it("is loading again while the line is read again", () => {
			void reader.credit.choose(file, line, "new");

			expect(reader.credit.answer).toEqual({ status: "loading" });
		});

		it("reads the line again on a retry", async () => {
			await reader.credit.retry();

			expect(reader.linesRead).toHaveLength(2);
		});

		it("reads the line again when it is opened", () => {
			expect(reader.open()).toEqual([]);
			expect(reader.linesRead).toHaveLength(2);
		});
	});

	describe("when git refuses an ignore list", () => {
		beforeEach(() => {
			reader.authors.refuseListOn(12, "could not open object name list: revs");
			return reader.credit.choose(file, line, "new");
		});

		it("says a list was refused", () => {
			expect(reader.credit.answer).toEqual({
				status: "failed",
				message: "could not open object name list: revs",
				listRefused: true,
			});
		});

		it("leaves the lists out on a retry rather than reading again", async () => {
			await reader.credit.retry();

			expect(reader.listsLeftOut).toBe(1);
			expect(reader.linesRead).toHaveLength(1);
		});
	});
});
