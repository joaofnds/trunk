import { beforeEach, describe, expect, it } from "vitest";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../__tests__/helpers/fake-line-authors.js";
import type { DiffLine, FileDiff } from "./command-replies.js";
import { LineCredit } from "./line-credit.svelte.js";
import type { DiffSides } from "./shown-file.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const COMMIT_DIFF: DiffSides = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
};
const FILE: FileDiff = {
	path: "src/backoff.ts",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [],
};

function fileAt(path: string): FileDiff {
	return { ...FILE, path };
}

function added(line: number): DiffLine {
	return {
		origin: "Add",
		content: "retry(2500)",
		old_lineno: null,
		new_lineno: line,
		spans: [],
		pairing: { kind: "unknown" },
	};
}

describe("LineCredit", () => {
	let authors: FakeLineAuthors;
	let enabled: boolean;
	let sides: DiffSides;
	let ignoreWhitespace: boolean;
	let listsLeftOut: number;

	function lineCredit(capacity = 100): LineCredit {
		return new LineCredit({
			authors,
			enabled: () => enabled,
			sides: () => sides,
			ignoreWhitespace: () => ignoreWhitespace,
			capacity,
			leaveListsOut: () => {
				listsLeftOut += 1;
			},
		});
	}

	beforeEach(() => {
		authors = new FakeLineAuthors();
		enabled = true;
		sides = COMMIT_DIFF;
		ignoreWhitespace = false;
		listsLeftOut = 0;
	});

	it("shows who last changed the line the reader chose", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);

		await credit.choose(FILE, line, "new");

		expect(credit.isCurrent(FILE, line, "new")).toBe(true);
		expect(credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("Ana Lima"),
		});
	});

	it("is loading while the author is being read", () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();

		void credit.choose(FILE, added(12), "new");

		expect(credit.answer).toEqual({ status: "loading" });
	});

	it("tells a screen reader who last changed the line the reader chose", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");

		expect(credit.news).toMatch(/^After, line 12, last changed by Ana Lima, /);
	});

	it("tells a screen reader which uncommitted change wrote the line", async () => {
		authors.seed(12, { commit: null, change: "keptByReview" });
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");

		expect(credit.news).toBe("After, line 12, kept by a review");
	});

	it("asks for the line as its side of the diff shows it, with the version the diff drew and its whitespace setting", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		ignoreWhitespace = true;
		const credit = lineCredit();
		const drawn = {
			...FILE,
			new_id: "2e30000000000000000000000000000000000000",
		};

		await credit.choose(drawn, added(12), "new");

		expect(authors.asked).toEqual([
			{
				side: COMMIT_DIFF.after,
				path: "src/backoff.ts",
				lines: { first: 12, last: 12 },
				shownId: "2e30000000000000000000000000000000000000",
				ignoreWhitespace: true,
			},
		]);
	});

	describe("where no line of the file can be credited", () => {
		beforeEach(() => {
			authors.refuse(COMMIT_DIFF.after, "filterDriver");
		});

		it("says why", async () => {
			const credit = lineCredit();

			await credit.choose(FILE, added(12), "new");

			expect(credit.answer).toEqual({
				status: "refused",
				reason: "filterDriver",
			});
		});

		it("tells a screen reader why", async () => {
			const credit = lineCredit();

			await credit.choose(FILE, added(12), "new");

			expect(credit.news).toBe(
				"After, line 12. Git runs this file through a filter driver, such as Git LFS, that Trunk cannot run.",
			);
		});

		it("asks once, however often the reader returns to the line", async () => {
			const credit = lineCredit();

			await credit.choose(FILE, added(12), "new");
			await credit.choose(FILE, added(12), "new");

			expect(authors.asked).toHaveLength(1);
		});

		it("opens nothing", async () => {
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");
			const opened: string[] = [];

			credit.open((author) => opened.push(author.name));

			expect([opened, authors.asked.length]).toEqual([[], 1]);
		});
	});

	describe("the line the pointer rests on", () => {
		it("shows who last changed it", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			const line = added(12);

			await credit.point(FILE, line, "new");

			expect(credit.isCurrent(FILE, line, "new")).toBe(true);
			expect(credit.answer).toEqual({
				status: "ready",
				change: aLineAuthor("Ana Lima"),
			});
		});

		it("tells a screen reader nothing of it", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.point(FILE, added(12), "new");

			expect(credit.news).toBe("");
		});
	});

	describe("in a file whose diff shows several lines", () => {
		const SHOWING: FileDiff = {
			...FILE,
			hunks: [
				{
					header: "@@ -11,0 +12,3 @@",
					old_start: 11,
					old_lines: 0,
					new_start: 12,
					new_lines: 3,
					lines: [added(12), added(13), added(14)],
				},
			],
		};

		beforeEach(() => {
			for (const line of [12, 13, 14])
				authors.seed(line, aLineAuthor(`${line}`));
		});

		it("reads every line it shows of a version at once", async () => {
			const credit = lineCredit();

			await credit.choose(SHOWING, added(13), "new");

			expect(authors.asked.map((span) => span.lines)).toEqual([
				{ first: 12, last: 14 },
			]);
		});

		it("answers another line of that version without reading again", async () => {
			const credit = lineCredit();
			await credit.choose(SHOWING, added(12), "new");

			void credit.point(SHOWING, added(14), "new");

			expect([credit.answer, authors.asked.length]).toEqual([
				{ status: "ready", change: aLineAuthor("14") },
				1,
			]);
		});

		it("reads nothing more for a line chosen while the lines holding it are read", async () => {
			const credit = lineCredit();
			authors.hold();
			const first = credit.choose(SHOWING, added(12), "new");

			const second = credit.point(SHOWING, added(14), "new");
			authors.release();
			await Promise.all([first, second]);

			expect([credit.answer, authors.asked.length]).toEqual([
				{ status: "ready", change: aLineAuthor("14") },
				1,
			]);
		});

		it("reads a line outside the lines it read together with them", async () => {
			authors.seed(20, aLineAuthor("20"));
			for (const line of [15, 16, 17, 18, 19])
				authors.seed(line, aLineAuthor(`${line}`));
			const credit = lineCredit();
			await credit.choose(SHOWING, added(12), "new");

			await credit.choose(SHOWING, added(20), "new");
			await credit.choose(SHOWING, added(13), "new");

			expect(authors.asked.map((span) => span.lines)).toEqual([
				{ first: 12, last: 14 },
				{ first: 12, last: 20 },
			]);
		});
	});

	describe("in a file read ahead of the reader", () => {
		const removed: DiffLine = {
			...added(12),
			origin: "Delete",
			old_lineno: 7,
			new_lineno: null,
		};
		const CHANGED: FileDiff = {
			...FILE,
			hunks: [
				{
					header: "@@ -7 +12,2 @@",
					old_start: 7,
					old_lines: 1,
					new_start: 12,
					new_lines: 2,
					lines: [removed, added(12), added(13)],
				},
			],
		};

		function changedAt(path: string): FileDiff {
			return { ...CHANGED, path };
		}

		it("answers the first line the pointer moves to at once", async () => {
			authors.seed(13, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.readAhead(CHANGED);

			void credit.point(CHANGED, added(13), "new");

			expect(credit.answer).toEqual({
				status: "ready",
				change: aLineAuthor("Ana Lima"),
			});
		});

		it("answers a removed line at once too", async () => {
			authors.seedAt(COMMIT_DIFF.before, 7, aLineAuthor("Bo Chen"));
			const credit = lineCredit();
			await credit.readAhead(CHANGED);

			void credit.point(CHANGED, removed, "old");

			expect(credit.answer).toEqual({
				status: "ready",
				change: aLineAuthor("Bo Chen"),
			});
		});

		it("marks no line", async () => {
			const credit = lineCredit();

			await credit.readAhead(CHANGED);

			expect([credit.answer, credit.chosenLine]).toEqual([
				{ status: "none" },
				null,
			]);
		});

		it("reads each version once, however often it is read ahead", async () => {
			const credit = lineCredit();

			await credit.readAhead(CHANGED);
			await credit.readAhead(CHANGED);

			expect(authors.asked.map((span) => [span.side, span.lines])).toEqual([
				[COMMIT_DIFF.after, { first: 12, last: 13 }],
				[COMMIT_DIFF.before, { first: 7, last: 7 }],
			]);
		});

		it("reads the line the reader moves to before the rest", async () => {
			const credit = lineCredit();
			authors.hold();
			const ahead = credit.readAhead(changedAt("a.ts"));

			void credit.point(changedAt("b.ts"), added(12), "new");
			authors.release();
			await ahead;

			expect(authors.asked.map((span) => [span.path, span.side])).toEqual([
				["a.ts", COMMIT_DIFF.after],
				["b.ts", COMMIT_DIFF.after],
				["a.ts", COMMIT_DIFF.before],
			]);
		});

		it("leaves the rest of a file once another is read ahead", async () => {
			const credit = lineCredit();
			authors.hold();
			const first = credit.readAhead(changedAt("a.ts"));

			const second = credit.readAhead(changedAt("b.ts"));
			authors.release();
			await Promise.all([first, second]);

			expect(authors.asked.map((span) => [span.path, span.side])).toEqual([
				["a.ts", COMMIT_DIFF.after],
				["b.ts", COMMIT_DIFF.after],
				["b.ts", COMMIT_DIFF.before],
			]);
		});

		it("reads nothing with the credit turned off", async () => {
			enabled = false;
			const credit = lineCredit();

			await credit.readAhead(CHANGED);

			expect(authors.asked).toEqual([]);
		});

		it("reads the reader's line after a file with nothing left to read", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.readAhead(FILE);

			await credit.point(CHANGED, added(12), "new");

			expect(credit.answer).toEqual({
				status: "ready",
				change: aLineAuthor("Ana Lima"),
			});
		});

		it("leaves the rest of the file once the credit is turned off", async () => {
			const credit = lineCredit();
			authors.hold();
			const ahead = credit.readAhead(CHANGED);

			enabled = false;
			authors.release();
			await ahead;

			expect(authors.asked.map((span) => span.side)).toEqual([
				COMMIT_DIFF.after,
			]);
		});

		it("tries again where the read ahead failed and the reader moves there", async () => {
			authors.failOn(12, "git is busy");
			const credit = lineCredit();
			await credit.readAhead(CHANGED);

			await credit.point(CHANGED, added(13), "new");

			expect(
				authors.asked.filter((span) => span.side === COMMIT_DIFF.after),
			).toHaveLength(2);
		});
	});

	it("asks for a line once, however often the reader returns to it", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		authors.seed(13, aLineAuthor("Bo Chen"));
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");
		await credit.choose(FILE, added(13), "new");
		await credit.choose(FILE, added(12), "new");

		expect(authors.asked.map((span) => span.lines)).toEqual([
			{ first: 12, last: 12 },
			{ first: 12, last: 13 },
		]);
		expect(credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("Ana Lima"),
		});
	});

	it("reads only the newest line chosen while a read is under way", async () => {
		for (const line of [12, 13, 14]) authors.seed(line, aLineAuthor(`${line}`));
		const credit = lineCredit();

		void credit.choose(FILE, added(12), "new");
		void credit.choose(FILE, added(13), "new");
		await credit.choose(FILE, added(14), "new");

		expect(authors.asked.map((span) => span.lines)).toEqual([
			{ first: 12, last: 12 },
			{ first: 12, last: 14 },
		]);
		expect(credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("14"),
		});
	});

	it("keeps as many files' reads as its capacity", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit(2);

		await credit.choose(fileAt("a.ts"), added(12), "new");
		await credit.choose(fileAt("b.ts"), added(12), "new");
		await credit.choose(fileAt("a.ts"), added(12), "new");

		expect(authors.asked.map((span) => span.path)).toEqual(["a.ts", "b.ts"]);
	});

	it("forgets the least recently read file past its capacity", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit(2);

		for (const path of ["a.ts", "b.ts", "c.ts", "a.ts"])
			await credit.choose(fileAt(path), added(12), "new");

		expect(authors.asked.map((span) => span.path)).toEqual([
			"a.ts",
			"b.ts",
			"c.ts",
			"a.ts",
		]);
	});

	describe("when the read fails", () => {
		it("says why", async () => {
			authors.failOn(12, "git blame timed out");
			const credit = lineCredit();

			await credit.choose(FILE, added(12), "new");

			expect(credit.answer).toEqual({
				status: "failed",
				message: "git blame timed out",
				listRefused: false,
			});
		});

		it("says git refused an ignore list where it did", async () => {
			authors.refuseListOn(12, "could not open object name list: revs");
			const credit = lineCredit();

			await credit.choose(FILE, added(12), "new");

			expect(credit.answer).toEqual({
				status: "failed",
				message: "could not open object name list: revs",
				listRefused: true,
			});
		});

		it("reads the line again when the reader returns to it", async () => {
			authors.failOn(12, "git blame timed out");
			const credit = lineCredit();

			await credit.choose(FILE, added(12), "new");
			await credit.choose(FILE, added(12), "new");

			expect(authors.asked).toHaveLength(2);
		});

		it("is loading again while the line is read again", async () => {
			authors.failOn(12, "git blame timed out");
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");

			void credit.choose(FILE, added(12), "new");

			expect(credit.answer).toEqual({ status: "loading" });
		});

		it("reads the reader's line again when asked to retry", async () => {
			authors.failOn(12, "git blame timed out");
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");

			await credit.retry();

			expect(authors.asked.map((span) => span.lines.first)).toEqual([12, 12]);
		});

		it("leaves the ignore lists out on a retry where git refused one", async () => {
			authors.refuseListOn(12, "could not open object name list: revs");
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");

			await credit.retry();

			expect([listsLeftOut, authors.asked.length]).toEqual([1, 1]);
		});
	});

	describe("reading again", () => {
		it("reads the reader's line again", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");

			await credit.reread();

			expect(authors.asked.map((span) => span.lines.first)).toEqual([12, 12]);
		});

		it("keeps the reader's line", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");

			await credit.reread();

			expect(credit.chosenLine).toEqual({
				file: FILE,
				side: "new",
				number: 12,
			});
		});

		it("tells a screen reader nothing of a line the pointer rests on", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.point(FILE, added(12), "new");

			await credit.reread();

			expect(credit.news).toBe("");
		});

		it("reads a line read before it again once the reader returns to it", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			authors.seed(13, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");
			await credit.choose(FILE, added(13), "new");
			await credit.reread();

			await credit.choose(FILE, added(12), "new");

			expect(authors.asked.map((span) => span.lines)).toEqual([
				{ first: 12, last: 12 },
				{ first: 12, last: 13 },
				{ first: 13, last: 13 },
				{ first: 12, last: 13 },
			]);
		});
	});

	describe("opening the reader's line", () => {
		function opener() {
			const opened: string[] = [];
			return {
				opened,
				open: (author: { name: string }) => opened.push(author.name),
			};
		}

		it("opens who last changed it", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");
			const { opened, open } = opener();

			credit.open(open);

			expect(opened).toEqual(["Ana Lima"]);
		});

		it("reads it again where the read failed", async () => {
			authors.failOn(12, "git blame timed out");
			const credit = lineCredit();
			await credit.choose(FILE, added(12), "new");
			const { opened, open } = opener();

			credit.open(open);

			expect(authors.asked.map((span) => span.lines.first)).toEqual([12, 12]);
			expect(opened).toEqual([]);
		});

		it("opens nothing while the line is read", () => {
			const credit = lineCredit();
			void credit.choose(FILE, added(12), "new");
			const { opened, open } = opener();

			credit.open(open);

			expect(opened).toEqual([]);
			expect(authors.asked).toHaveLength(1);
		});
	});

	it("reads nothing on a retry before the reader chooses a line", async () => {
		const credit = lineCredit();

		await credit.retry();

		expect(authors.asked).toEqual([]);
	});

	describe("when the credit is turned off", () => {
		it("says so", () => {
			const credit = lineCredit();
			const wasOn = credit.enabled;

			enabled = false;

			expect(wasOn).toBe(true);
			expect(credit.enabled).toBe(false);
		});

		it("reads nothing and marks no line", async () => {
			enabled = false;
			const credit = lineCredit();
			const line = added(12);

			await credit.choose(FILE, line, "new");

			expect(authors.asked).toEqual([]);
			expect(credit.isCurrent(FILE, line, "new")).toBe(false);
		});

		it("stops marking the line it was showing", async () => {
			authors.seed(12, aLineAuthor("Ana Lima"));
			const credit = lineCredit();
			const line = added(12);
			await credit.choose(FILE, line, "new");

			enabled = false;

			expect(credit.isCurrent(FILE, line, "new")).toBe(false);
		});
	});

	describe("in a file shown whole", () => {
		function shown(line: number): DiffLine {
			return {
				origin: "Context",
				content: "retry(2500)",
				old_lineno: line,
				new_lineno: line,
				spans: [],
				pairing: { kind: "unknown" },
			};
		}

		beforeEach(() => {
			sides = {
				before: { type: "workingTree" },
				after: { type: "workingTree" },
			};
		});

		it("asks for the line as the working tree shows it", async () => {
			authors.seed(4, { commit: null, change: "unstaged" });
			const credit = lineCredit();

			await credit.choose(FILE, shown(4), "new");

			expect(authors.asked).toMatchObject([
				{ side: { type: "workingTree" }, lines: { first: 4, last: 4 } },
			]);
			expect(credit.answer).toEqual({
				status: "ready",
				change: { commit: null, change: "unstaged" },
			});
		});

		it("knows the line it credits as the reader's", async () => {
			authors.seed(4, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.choose(FILE, shown(4), "new");

			expect(credit.isCurrent(FILE, shown(4), "new")).toBe(true);
		});
	});

	describe("in the unstaged diff", () => {
		const unchanged: DiffLine = {
			origin: "Context",
			content: "retry(2500)",
			old_lineno: 4,
			new_lineno: 6,
			spans: [],
			pairing: { kind: "unknown" },
		};

		beforeEach(() => {
			sides = {
				before: { type: "index" },
				after: { type: "workingTree" },
			};
			authors.seed(3, { commit: null, change: "unstaged" });
		});

		it("credits a line only the working tree holds to the unstaged change", async () => {
			const credit = lineCredit();
			const line = added(3);

			await credit.choose(FILE, line, "new");

			expect(credit.isCurrent(FILE, line, "new")).toBe(true);
			expect(credit.answer).toEqual({
				status: "ready",
				change: { commit: null, change: "unstaged" },
			});
		});

		it("tells a screen reader the unstaged change wrote the line", async () => {
			const credit = lineCredit();

			await credit.choose(FILE, added(3), "new");

			expect(credit.news).toBe("After, line 3, unstaged");
		});

		it("tells a screen reader the number the line has where it is shown", async () => {
			authors.seed(6, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.choose(FILE, unchanged, "new");

			expect(credit.news).toMatch(/^After, line 6, last changed by Ana Lima, /);
		});

		it("marks only the half the reader chose of an unchanged line", async () => {
			authors.seed(6, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.choose(FILE, unchanged, "new");

			expect(credit.isCurrent(FILE, unchanged, "old")).toBe(false);
		});

		it("opens nothing for a change no commit holds", async () => {
			const credit = lineCredit();
			await credit.choose(FILE, added(3), "new");
			const opened: string[] = [];

			credit.open((author) => opened.push(author.name));

			expect(opened).toEqual([]);
		});
	});

	it("reads the line again once the whitespace setting changes", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		await credit.choose(FILE, added(12), "new");

		ignoreWhitespace = true;
		await credit.choose(FILE, added(12), "new");

		expect(authors.asked.map((span) => span.ignoreWhitespace)).toEqual([
			false,
			true,
		]);
	});

	it("forgets every line it read and the reader's line once the files change", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);
		await credit.choose(FILE, line, "new");

		credit.forget();
		await credit.choose(FILE, line, "new");

		expect(authors.asked.map((span) => span.lines.first)).toEqual([12, 12]);
	});

	it("keeps nothing of a read the files changed under", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);
		const reading = credit.choose(FILE, line, "new");
		credit.forget();
		authors.seed(12, aLineAuthor("Bo Chen"));
		await reading;

		await credit.choose(FILE, line, "new");

		expect(credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("Bo Chen"),
		});
	});

	it("names no line once it forgets what it read", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		await credit.choose(FILE, added(12), "new");

		credit.forget();

		expect(credit.chosenLine).toBeNull();
	});

	it("moves off its line when the reader chooses one no commit holds", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);
		const marker: DiffLine = {
			origin: "NoNewline",
			content: "",
			old_lineno: null,
			new_lineno: null,
			spans: [],
			pairing: { kind: "unknown" },
		};
		await credit.choose(FILE, line, "new");

		await credit.choose(FILE, marker, "new");

		expect(credit.isCurrent(FILE, line, "new")).toBe(false);
	});

	it("marks only the line the reader chose", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");

		expect(credit.isCurrent(FILE, added(13), "new")).toBe(false);
	});

	it("keeps marking its line when the diff is read again", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		await credit.choose(FILE, added(12), "new");

		const reread = added(12);

		expect(credit.isCurrent(FILE, reread, "new")).toBe(true);
	});

	it("marks the line only in the file the reader chose it in", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);

		await credit.choose(FILE, line, "new");

		const other = { ...FILE, path: "src/retry.ts" };
		expect(credit.isCurrent(other, line, "new")).toBe(false);
	});

	it("marks only the side of the line the reader chose", async () => {
		authors.seed(5, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const unchanged: DiffLine = {
			origin: "Context",
			content: "retry(2500)",
			old_lineno: 4,
			new_lineno: 5,
			spans: [],
			pairing: { kind: "unknown" },
		};

		await credit.choose(FILE, unchanged, "new");

		expect(credit.isCurrent(FILE, unchanged, "old")).toBe(false);
	});

	it("marks no line once cleared", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);
		await credit.choose(FILE, line, "new");

		credit.clear();

		expect(credit.isCurrent(FILE, line, "new")).toBe(false);
	});

	it("names the file, side and number of the line the reader chose", async () => {
		const credit = lineCredit();
		const removed: DiffLine = { ...added(0), old_lineno: 7, new_lineno: null };

		await credit.choose(FILE, removed, "old");

		expect(credit.chosenLine).toEqual({ file: FILE, side: "old", number: 7 });
	});

	it("names no line before the reader chooses one", () => {
		const credit = lineCredit();

		expect(credit.chosenLine).toBeNull();
	});

	it("names no line while the credit is turned off", async () => {
		const credit = lineCredit();
		await credit.choose(FILE, added(12), "new");

		enabled = false;

		expect(credit.chosenLine).toBeNull();
	});
});
