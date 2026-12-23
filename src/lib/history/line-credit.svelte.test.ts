import { beforeEach, describe, expect, it } from "vitest";
import { CreditedReader } from "../../__tests__/helpers/credited-reader.js";
import {
	added,
	changedFile,
	removed,
	unchanged,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import type { DiffLine } from "../command-replies.js";
import { LineCredit } from "./line-credit.svelte.js";

const file = changedFile([]);
const line = added("retry(2500)", 12);

describe(LineCredit, () => {
	let reader: CreditedReader;

	beforeEach(() => {
		reader = new CreditedReader();
		reader.authors.seed(12, aLineAuthor("Ana Lima"));
	});

	it("shows who last changed the line the reader chose", async () => {
		await reader.credit.choose(file, line, "new");

		expect(reader.credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("Ana Lima"),
		});
	});

	it("is loading while the author is being read", () => {
		void reader.credit.choose(file, line, "new");

		expect(reader.credit.answer).toEqual({ status: "loading" });
	});

	it("shows who last changed the line the pointer rests on", async () => {
		await reader.credit.point(file, line, "new");

		expect(reader.credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("Ana Lima"),
		});
	});

	describe("the line it names", () => {
		it("is none before the reader chooses one", () => {
			expect(reader.credit.chosenLine).toBeNull();
		});

		it("is the one the reader chose, by the side that shows it", async () => {
			await reader.credit.choose(file, removed("retry(1000)", 7), "old");

			expect(reader.credit.chosenLine).toEqual({
				file,
				side: "old",
				number: 7,
			});
		});

		it("is none once cleared", async () => {
			await reader.credit.choose(file, line, "new");

			reader.credit.clear();

			expect(reader.credit.chosenLine).toBeNull();
		});

		it("is none once the reader chooses one no version holds", async () => {
			const marker: DiffLine = {
				...line,
				origin: "NoNewline",
				new_lineno: null,
			};
			await reader.credit.choose(file, line, "new");

			await reader.credit.choose(file, marker, "new");

			expect(reader.credit.chosenLine).toBeNull();
		});
	});

	describe("marking the reader's line", () => {
		beforeEach(() => reader.credit.choose(file, line, "new"));

		it("marks it in a diff read again", () => {
			const reread = { ...line };

			expect(reader.credit.isCurrent(file, reread, "new")).toBe(true);
		});

		it("leaves the file's other lines unmarked", () => {
			const next = added("retry(5000)", 13);

			expect(reader.credit.isCurrent(file, next, "new")).toBe(false);
		});

		it("leaves the same line of another file unmarked", () => {
			const other = changedFile([], "src/retry.ts");

			expect(reader.credit.isCurrent(other, line, "new")).toBe(false);
		});

		it("leaves the other half of an unchanged line unmarked", async () => {
			const both = unchanged("backoff()", 4, 5);

			await reader.credit.choose(file, both, "new");

			expect(reader.credit.isCurrent(file, both, "old")).toBe(false);
		});
	});

	describe("what a screen reader hears", () => {
		it("is who last changed the line the reader chose", async () => {
			await reader.credit.choose(file, line, "new");

			expect(reader.credit.news).toMatch(
				/^After, line 12, last changed by Ana Lima, /,
			);
		});

		it("counts the line in the half it was chosen in", async () => {
			reader.authors.seed(6, aLineAuthor("Ana Lima"));

			await reader.credit.choose(file, unchanged("backoff()", 4, 6), "new");

			expect(reader.credit.news).toMatch(/^After, line 6, /);
		});

		it.each([
			["unstaged", "After, line 12, unstaged"],
			["keptByReview", "After, line 12, kept by a review"],
		] as const)("names a change that is %s", async (change, news) => {
			reader.authors.seed(12, { commit: null, change });

			await reader.credit.choose(file, line, "new");

			expect(reader.credit.news).toBe(news);
		});

		it("is nothing for a line the pointer rests on", async () => {
			await reader.credit.point(file, line, "new");

			expect(reader.credit.news).toBe("");
		});

		it("is still nothing once that line is read again", async () => {
			await reader.credit.point(file, line, "new");

			await reader.credit.reread();

			expect(reader.credit.news).toBe("");
		});
	});

	describe("opening the reader's line", () => {
		it("leads to who last changed it", async () => {
			await reader.credit.choose(file, line, "new");

			expect(reader.open()).toEqual(["Ana Lima"]);
		});

		it("leads nowhere while the line is read", () => {
			void reader.credit.choose(file, line, "new");

			expect(reader.open()).toEqual([]);
			expect(reader.linesRead).toHaveLength(1);
		});

		it("leads nowhere from a change no commit holds", async () => {
			reader.authors.seed(12, { commit: null, change: "unstaged" });
			await reader.credit.choose(file, line, "new");

			expect(reader.open()).toEqual([]);
		});
	});

	describe("when the credit is turned off", () => {
		it("reads nothing for a line chosen", async () => {
			reader.enabled = false;

			await reader.credit.choose(file, line, "new");

			expect(reader.linesRead).toEqual([]);
		});

		it("neither names nor marks the line it was showing", async () => {
			await reader.credit.choose(file, line, "new");

			reader.enabled = false;

			expect(reader.credit.chosenLine).toBeNull();
			expect(reader.credit.isCurrent(file, line, "new")).toBe(false);
		});
	});
});
