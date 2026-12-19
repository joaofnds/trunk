import { beforeEach, describe, expect, it } from "vitest";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../__tests__/helpers/fake-line-authors.js";
import type { DiffSides, Layers } from "./blame-target.js";
import { LineCredit } from "./line-credit.svelte.js";
import type { DiffLine, FileDiff } from "./types.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const COMMIT_DIFF: DiffSides = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
	afterIsLocalWork: false,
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

function added(line: number): DiffLine {
	return {
		origin: "Add",
		content: "retry(2500)",
		old_lineno: null,
		new_lineno: line,
		spans: [],
	};
}

describe("LineCredit", () => {
	let authors: FakeLineAuthors;
	let enabled: boolean;
	let sides: DiffSides;
	let layers: Layers;
	let listsLeftOut: number;

	function lineCredit(capacity = 100): LineCredit {
		return new LineCredit({
			authors,
			enabled: () => enabled,
			sides: () => sides,
			layers: () => layers,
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
		layers = {};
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

	it("tells a screen reader a line a review snapshot keeps is uncommitted", async () => {
		authors.seed(12, { commit: null, layer: null, stashed: false });
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");

		expect(credit.news).toBe("After, line 12, uncommitted");
	});

	it("tells a screen reader a line a stash saved is stashed, and in which layer", async () => {
		authors.seed(12, { commit: null, layer: "staged", stashed: true });
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");

		expect(credit.news).toBe("After, line 12, stashed, staged");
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

	it("asks for a line once, however often the reader returns to it", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		authors.seed(13, aLineAuthor("Bo Chen"));
		const credit = lineCredit();

		await credit.choose(FILE, added(12), "new");
		await credit.choose(FILE, added(13), "new");
		await credit.choose(FILE, added(12), "new");

		expect(authors.asked.map((target) => target.line)).toEqual([12, 13]);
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

		expect(authors.asked.map((target) => target.line)).toEqual([12, 14]);
		expect(credit.answer).toEqual({
			status: "ready",
			change: aLineAuthor("14"),
		});
	});

	it("keeps as many authors as its capacity", async () => {
		for (const line of [12, 13]) authors.seed(line, aLineAuthor(`${line}`));
		const credit = lineCredit(2);

		await credit.choose(FILE, added(12), "new");
		await credit.choose(FILE, added(13), "new");
		await credit.choose(FILE, added(12), "new");

		expect(authors.asked.map((target) => target.line)).toEqual([12, 13]);
	});

	it("forgets the least recently read author past its capacity", async () => {
		for (const line of [12, 13, 14]) authors.seed(line, aLineAuthor(`${line}`));
		const credit = lineCredit(2);

		await credit.choose(FILE, added(12), "new");
		await credit.choose(FILE, added(13), "new");
		await credit.choose(FILE, added(14), "new");
		await credit.choose(FILE, added(12), "new");

		expect(authors.asked.map((target) => target.line)).toEqual([
			12, 13, 14, 12,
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

			expect(authors.asked.map((target) => target.line)).toEqual([12, 12]);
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

			expect(authors.asked.map((target) => target.line)).toEqual([12, 12]);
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

			expect(authors.asked.map((target) => target.line)).toEqual([
				12, 13, 13, 12,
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

			expect(authors.asked.map((target) => target.line)).toEqual([12, 12]);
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
		/** The working tree's change to the file, which adds its first line. */
		const ADDS_TOP: FileDiff = {
			...FILE,
			hunks: [
				{
					header: "@@ -0,0 +1 @@",
					old_start: 0,
					old_lines: 0,
					new_start: 1,
					new_lines: 1,
					lines: [added(1)],
				},
			],
		};

		function shown(line: number): DiffLine {
			return {
				origin: "Context",
				content: "retry(2500)",
				old_lineno: line,
				new_lineno: line,
				spans: [],
			};
		}

		beforeEach(() => {
			sides = {
				before: { type: "workingTree" },
				after: { type: "workingTree" },
				afterIsLocalWork: false,
			};
			layers = { unstaged: ADDS_TOP };
		});

		it("credits a line as the index holds it, past the lines the working tree added", async () => {
			authors.seed(3, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.choose(FILE, shown(4), "new");

			expect(credit.answer).toEqual({
				status: "ready",
				change: aLineAuthor("Ana Lima"),
			});
		});

		it("knows the line it credits as the reader's", async () => {
			authors.seed(3, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.choose(FILE, shown(4), "new");

			expect(credit.isCurrent(FILE, shown(4), "new")).toBe(true);
		});

		it("reads a line the working tree added as unstaged, without asking git", async () => {
			const credit = lineCredit();

			await credit.choose(FILE, shown(1), "new");

			expect(authors.asked).toEqual([]);
			expect(credit.answer).toEqual({
				status: "ready",
				change: { commit: null, layer: "unstaged", stashed: false },
			});
		});

		it("reads the reader's line again where what the working tree changes now places it", async () => {
			authors.seed(1, aLineAuthor("Ana Lima"));
			layers = { unstaged: null };
			const credit = lineCredit();
			await credit.choose(FILE, shown(1), "new");
			layers = { unstaged: ADDS_TOP };

			await credit.reread();

			expect(credit.answer).toEqual({
				status: "ready",
				change: { commit: null, layer: "unstaged", stashed: false },
			});
		});

		it("credits no line before what the working tree changes is read", async () => {
			layers = {};
			const credit = lineCredit();

			await credit.choose(FILE, shown(4), "new");

			expect(credit.answer).toEqual({ status: "none" });
		});
	});

	describe("in the unstaged diff", () => {
		const unchanged: DiffLine = {
			origin: "Context",
			content: "retry(2500)",
			old_lineno: 4,
			new_lineno: 6,
			spans: [],
		};

		beforeEach(() => {
			sides = {
				before: { type: "index" },
				after: { type: "workingTree" },
				afterIsLocalWork: false,
			};
		});

		it("reads a line only the working tree holds as unstaged, without asking git", async () => {
			const credit = lineCredit();
			const line = added(3);

			await credit.choose(FILE, line, "new");

			expect(authors.asked).toEqual([]);
			expect(credit.isCurrent(FILE, line, "new")).toBe(true);
			expect(credit.answer).toEqual({
				status: "ready",
				change: { commit: null, layer: "unstaged", stashed: false },
			});
		});

		it("tells a screen reader the line is not committed and in which layer", async () => {
			const credit = lineCredit();

			await credit.choose(FILE, added(3), "new");

			expect(credit.news).toBe("After, line 3, uncommitted, unstaged");
		});

		it("tells a screen reader the number the line has where it is shown", async () => {
			authors.seed(4, aLineAuthor("Ana Lima"));
			const credit = lineCredit();

			await credit.choose(FILE, unchanged, "new");

			expect(credit.news).toMatch(/^After, line 6, last changed by Ana Lima, /);
		});

		it("marks only the half the reader chose of a line both halves read from the index", async () => {
			authors.seed(4, aLineAuthor("Ana Lima"));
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

	it("forgets every line it read and the reader's line once the files change", async () => {
		authors.seed(12, aLineAuthor("Ana Lima"));
		const credit = lineCredit();
		const line = added(12);
		await credit.choose(FILE, line, "new");

		credit.forget();
		await credit.choose(FILE, line, "new");

		expect(authors.asked.map((target) => target.line)).toEqual([12, 12]);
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

	describe("where it is drawn", () => {
		it("is drawn outside the rows until a row draws it", () => {
			const credit = lineCredit();

			expect(credit.drawnInRow).toBe(false);
		});

		it("is drawn in the row that has room for it", () => {
			const credit = lineCredit();

			credit.drawInRow({}, true);

			expect(credit.drawnInRow).toBe(true);
		});

		it("is drawn outside the rows when its row has no room for it", () => {
			const credit = lineCredit();

			credit.drawInRow({}, false);

			expect(credit.drawnInRow).toBe(false);
		});

		it("stays in its row when a row it left lets go of it", () => {
			const credit = lineCredit();
			const left = {};
			const reached = {};
			credit.drawInRow(left, true);
			credit.drawInRow(reached, true);

			credit.drawInRow(left, false);

			expect(credit.drawnInRow).toBe(true);
		});

		it("is drawn outside the rows once the row drawing it lets go", () => {
			const credit = lineCredit();
			const row = {};
			credit.drawInRow(row, true);

			credit.drawInRow(row, false);

			expect(credit.drawnInRow).toBe(false);
		});
	});
});
