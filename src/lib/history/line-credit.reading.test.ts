import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	COMMIT_SIDES,
	CreditedReader,
} from "../../__tests__/helpers/credited-reader.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { LineCredit } from "./line-credit.svelte.js";

const file = changedFile([]);
const line = added("retry(2500)", 12);
const next = added("retry(5000)", 13);

describe(LineCredit, () => {
	describe("what it reads", () => {
		it("is the line as its side of the diff shows it", async () => {
			const reader = new CreditedReader();
			reader.ignoreWhitespace = true;
			const newId = anObjectId("2e30000000000000000000000000000000000000");

			await reader.credit.choose({ ...file, new_id: newId }, line, "new");

			expect(reader.authors.asked).toEqual([
				{
					side: COMMIT_SIDES.after,
					path: "src/main.ts",
					lines: { first: 12, last: 12 },
					shownId: newId,
					ignoreWhitespace: true,
				},
			]);
		});

		it("is the working tree's line in a file shown whole", async () => {
			const reader = new CreditedReader({
				sides: {
					before: { type: "workingTree" },
					after: { type: "workingTree" },
				},
			});

			await reader.credit.choose(file, unchanged("retry(2500)", 4), "new");

			expect(reader.authors.asked).toMatchObject([
				{ side: { type: "workingTree" }, lines: { first: 4, last: 4 } },
			]);
		});

		it("is a line once, however often the reader returns to it", async () => {
			const reader = new CreditedReader();

			await reader.credit.choose(file, line, "new");
			await reader.credit.choose(file, next, "new");
			await reader.credit.choose(file, line, "new");

			expect(reader.linesRead).toEqual([
				{ first: 12, last: 12 },
				{ first: 12, last: 13 },
			]);
		});

		it("is only the newest line chosen while another is read", async () => {
			const reader = new CreditedReader();
			const last = added("retry(9000)", 14);

			void reader.credit.choose(file, line, "new");
			void reader.credit.choose(file, next, "new");
			await reader.credit.choose(file, last, "new");

			expect(reader.linesRead).toEqual([
				{ first: 12, last: 12 },
				{ first: 12, last: 14 },
			]);
			expect(reader.credit.answer).toMatchObject({
				change: { name: "Line 14" },
			});
		});

		it("is the line again once the whitespace setting changes", async () => {
			const reader = new CreditedReader();
			await reader.credit.choose(file, line, "new");

			reader.ignoreWhitespace = true;
			await reader.credit.choose(file, line, "new");

			expect(
				reader.authors.asked.map(({ ignoreWhitespace }) => ignoreWhitespace),
			).toEqual([false, true]);
		});
	});

	describe("in a file whose diff shows several lines", () => {
		const showing = changedFile([
			hunkWith("@@ -11,0 +12,3 @@", [line, next, added("retry(9000)", 14)]),
		]);
		let reader: CreditedReader;

		beforeEach(() => {
			reader = new CreditedReader();
		});

		it("reads every line shown of a version at once", async () => {
			await reader.credit.choose(showing, next, "new");

			expect(reader.linesRead).toEqual([{ first: 12, last: 14 }]);
		});

		it("answers another of them at once", async () => {
			await reader.credit.choose(showing, line, "new");

			void reader.credit.point(showing, next, "new");

			expect(reader.credit.answer).toMatchObject({
				change: { name: "Line 13" },
			});
			expect(reader.linesRead).toHaveLength(1);
		});

		it("reads nothing more for one chosen while they are read", async () => {
			reader.authors.hold();
			const first = reader.credit.choose(showing, line, "new");

			const second = reader.credit.point(showing, next, "new");
			reader.authors.release();
			await Promise.all([first, second]);

			expect(reader.credit.answer).toMatchObject({
				change: { name: "Line 13" },
			});
			expect(reader.linesRead).toHaveLength(1);
		});

		it("reads a line outside them together with them", async () => {
			await reader.credit.choose(showing, line, "new");

			await reader.credit.choose(showing, added("give up()", 20), "new");
			await reader.credit.choose(showing, next, "new");

			expect(reader.linesRead).toEqual([
				{ first: 12, last: 14 },
				{ first: 12, last: 20 },
			]);
		});
	});

	describe("how many files it remembers", () => {
		const files = ["a.ts", "b.ts", "c.ts"].map((path) => changedFile([], path));
		const [first, second, third] = files;

		it("is as many as its capacity", async () => {
			const reader = new CreditedReader({ capacity: 2 });
			await reader.credit.choose(first, line, "new");
			await reader.credit.choose(second, line, "new");

			await reader.credit.choose(first, line, "new");

			expect(reader.authors.asked.map(({ path }) => path)).toEqual([
				"a.ts",
				"b.ts",
			]);
		});

		it("leaves out the one read longest ago", async () => {
			const reader = new CreditedReader({ capacity: 2 });
			await reader.credit.choose(first, line, "new");
			await reader.credit.choose(second, line, "new");
			await reader.credit.choose(third, line, "new");

			await reader.credit.choose(first, line, "new");

			expect(reader.authors.asked.map(({ path }) => path)).toEqual([
				"a.ts",
				"b.ts",
				"c.ts",
				"a.ts",
			]);
		});
	});

	describe("reading again", () => {
		it("reads the reader's line again and stays on it", async () => {
			const reader = new CreditedReader();
			await reader.credit.choose(file, line, "new");

			await reader.credit.reread();

			expect(reader.linesRead).toEqual([
				{ first: 12, last: 12 },
				{ first: 12, last: 12 },
			]);
			expect(reader.credit.chosenLine).toEqual({
				file,
				side: "new",
				number: 12,
			});
		});

		it("forgets the lines read before it", async () => {
			const reader = new CreditedReader();
			await reader.credit.choose(file, line, "new");
			await reader.credit.choose(file, next, "new");
			await reader.credit.reread();

			await reader.credit.choose(file, line, "new");

			expect(reader.linesRead).toEqual([
				{ first: 12, last: 12 },
				{ first: 12, last: 13 },
				{ first: 13, last: 13 },
				{ first: 12, last: 13 },
			]);
		});
	});

	describe("once the files change", () => {
		it("names no line", async () => {
			const reader = new CreditedReader();
			await reader.credit.choose(file, line, "new");

			reader.credit.forget();

			expect(reader.credit.chosenLine).toBeNull();
		});

		it("reads a line it had read again", async () => {
			const reader = new CreditedReader();
			await reader.credit.choose(file, line, "new");

			reader.credit.forget();
			await reader.credit.choose(file, line, "new");

			expect(reader.linesRead).toHaveLength(2);
		});

		it("keeps nothing of a read under way", async () => {
			const reader = new CreditedReader();
			reader.authors.seed(12, aLineAuthor("Ana Lima"));
			const reading = reader.credit.choose(file, line, "new");
			reader.credit.forget();
			reader.authors.seed(12, aLineAuthor("Bo Chen"));
			await reading;

			await reader.credit.choose(file, line, "new");

			expect(reader.credit.answer).toMatchObject({
				change: { name: "Bo Chen" },
			});
		});
	});
});
