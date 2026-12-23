import { beforeEach, describe, expect, it } from "vitest";
import { makeLineRow } from "../../__tests__/helpers/factories.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import type { DiffLine, FileDiff } from "../command-replies.js";
import type { DiffRow } from "../diff/diff-rows.js";
import type { DiffSides } from "../diff/diff-sides.js";
import {
	BlameColumn,
	inlineShownLines,
	splitShownLines,
} from "./blame-column.svelte.js";
import type { UncommittedChange } from "./line-author.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const COMMIT_DIFF: DiffSides = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
};

const CONTEXT_BEFORE: DiffLine = {
	origin: "Context",
	content: "const attempts = 3;",
	old_lineno: 10,
	new_lineno: 10,
	spans: [],
	pairing: { kind: "unknown" },
};
const REMOVED: DiffLine = {
	origin: "Delete",
	content: "retry(1000)",
	old_lineno: 11,
	new_lineno: null,
	spans: [],
	pairing: { kind: "unknown" },
};
const ADDED: DiffLine = {
	origin: "Add",
	content: "retry(2500)",
	old_lineno: null,
	new_lineno: 11,
	spans: [],
	pairing: { kind: "unknown" },
};
const ADDED_NEXT: DiffLine = {
	origin: "Add",
	content: "backOff()",
	old_lineno: null,
	new_lineno: 12,
	spans: [],
	pairing: { kind: "unknown" },
};
const CONTEXT_AFTER: DiffLine = {
	origin: "Context",
	content: "return result;",
	old_lineno: 12,
	new_lineno: 13,
	spans: [],
	pairing: { kind: "unknown" },
};
const CONTEXT_FURTHER_ON: DiffLine = {
	origin: "Context",
	content: "export { retry };",
	old_lineno: 40,
	new_lineno: 41,
	spans: [],
	pairing: { kind: "unknown" },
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
	hunks: [
		{
			header: "@@ -10,3 +10,4 @@",
			old_start: 10,
			old_lines: 3,
			new_start: 10,
			new_lines: 4,
			lines: [CONTEXT_BEFORE, REMOVED, ADDED, ADDED_NEXT, CONTEXT_AFTER],
		},
	],
};

const ANA = { ...aLineAuthor("Ana Lima"), commit: SHOWN };
const BO = {
	...aLineAuthor("Bo Chen"),
	commit: "b0b0000000000000000000000000000000000000",
};
const CY = {
	...aLineAuthor("Cy Park"),
	commit: "c1c1000000000000000000000000000000000000",
};
const STAGED: UncommittedChange = { commit: null, change: "staged" };
const UNSTAGED: UncommittedChange = { commit: null, change: "unstaged" };
const HEAD = { type: "head" } as const;
const INDEX = { type: "index" } as const;
const WORKING_TREE = { type: "workingTree" } as const;

/** What the column asks for over lines `first` to `last` of `side`. */
function spanOf(side: DiffSides["after"], first: number, last: number) {
	return {
		side,
		path: "src/backoff.ts",
		lines: { first, last },
		shownId: null,
		ignoreWhitespace: false,
	};
}

describe("BlameColumn", () => {
	let authors: FakeLineAuthors;
	let sides: DiffSides;
	let ignoreWhitespace: boolean;

	function blameColumn(): BlameColumn {
		return new BlameColumn({
			authors,
			sides: () => sides,
			ignoreWhitespace: () => ignoreWhitespace,
		});
	}

	beforeEach(() => {
		authors = new FakeLineAuthors();
		sides = COMMIT_DIFF;
		ignoreWhitespace = false;
		authors.seedAt(COMMIT_DIFF.before, 10, BO);
		authors.seedAt(COMMIT_DIFF.before, 11, CY);
		authors.seedAt(COMMIT_DIFF.before, 12, BO);
		authors.seedAt(COMMIT_DIFF.after, 10, BO);
		authors.seedAt(COMMIT_DIFF.after, 11, ANA);
		authors.seedAt(COMMIT_DIFF.after, 12, ANA);
		authors.seedAt(COMMIT_DIFF.after, 13, BO);
	});

	it("names the author on the first row of a run and continues it on the rest", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(
			column.cells([
				{ line: ADDED, side: "new" },
				{ line: ADDED_NEXT, side: "new" },
			]),
		).toEqual([
			{ kind: "start", change: ANA },
			{ kind: "continued", change: ANA },
		]);
	});

	it("starts a run where the commit changes", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(
			column.cells([
				{ line: CONTEXT_BEFORE, side: "new" },
				{ line: ADDED, side: "new" },
			]),
		).toEqual([
			{ kind: "start", change: BO },
			{ kind: "start", change: ANA },
		]);
	});

	it("starts a run where the rows move to the other side of the change", async () => {
		const column = blameColumn();
		authors.seedAt(COMMIT_DIFF.before, 11, BO);

		await column.open(FILE);

		expect(
			column.cells([
				{ line: CONTEXT_BEFORE, side: "new" },
				{ line: REMOVED, side: "old" },
			]),
		).toEqual([
			{ kind: "start", change: BO },
			{ kind: "start", change: BO },
		]);
	});

	it("credits a removed row in the version before the change", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(column.cells([{ line: REMOVED, side: "old" }])).toEqual([
			{ kind: "start", change: CY },
		]);
	});

	it("reads each version once, over the lines the file shows from it", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(authors.asked).toEqual([
			spanOf(COMMIT_DIFF.before, 10, 12),
			spanOf(COMMIT_DIFF.after, 10, 13),
		]);
	});

	it("asks with the versions the diff drew and its whitespace setting", async () => {
		ignoreWhitespace = true;
		const column = blameColumn();

		await column.open({ ...FILE, old_id: "01d0", new_id: "2e30" });

		expect(
			authors.asked.map(({ shownId, ignoreWhitespace }) => [
				shownId,
				ignoreWhitespace,
			]),
		).toEqual([
			["01d0", true],
			["2e30", true],
		]);
	});

	describe("where no line of one side's file can be credited", () => {
		beforeEach(() => {
			authors.refuse(COMMIT_DIFF.after, "tooLarge");
		});

		it("says why beside that side's rows, once per run", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(
				column.cells([
					{ line: ADDED, side: "new" },
					{ line: ADDED_NEXT, side: "new" },
				]),
			).toEqual([
				{ kind: "refused", reason: "tooLarge", starts: true },
				{ kind: "refused", reason: "tooLarge", starts: false },
			]);
		});

		it("credits the other side's rows", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(column.cells([{ line: REMOVED, side: "old" }])).toEqual([
				{ kind: "start", change: CY },
			]);
		});

		it("is ready, since a refusal is an answer", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(column.status).toEqual({ kind: "ready" });
		});
	});

	it("shows nothing beside a row that holds no line and starts a run after it", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(
			column.cells([
				{ line: ADDED, side: "new" },
				null,
				{ line: ADDED_NEXT, side: "new" },
			]),
		).toEqual([
			{ kind: "start", change: ANA },
			{ kind: "none" },
			{ kind: "start", change: ANA },
		]);
	});

	it("shows nothing beside a line outside the ones the column read", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(column.cells([{ line: CONTEXT_FURTHER_ON, side: "new" }])).toEqual([
			{ kind: "none" },
		]);
	});

	it("shows nothing while the column reads", () => {
		const column = blameColumn();
		authors.hold();

		void column.open(FILE);

		expect(column.cells([{ line: ADDED, side: "new" }])).toEqual([
			{ kind: "none" },
		]);
	});

	it("shows nothing from an earlier read while it reads again", async () => {
		const column = blameColumn();
		await column.open(FILE);
		authors.hold();

		void column.open(FILE);

		expect(column.cells([{ line: ADDED, side: "new" }])).toEqual([
			{ kind: "none" },
		]);
	});

	it("forgets what it read once it closes", async () => {
		const column = blameColumn();
		await column.open(FILE);
		authors.hold();

		column.close();
		void column.open(FILE);

		expect(column.cells([{ line: ADDED, side: "new" }])).toEqual([
			{ kind: "none" },
		]);
	});

	describe("file", () => {
		it("is none until the column opens", () => {
			expect(blameColumn().file).toBeNull();
		});

		it("is the file the column opened on while it reads", () => {
			const column = blameColumn();
			authors.hold();

			void column.open(FILE);

			expect(column.file).toBe(FILE);
		});

		it("is none again once the column closes", async () => {
			const column = blameColumn();
			await column.open(FILE);

			column.close();

			expect(column.file).toBeNull();
		});
	});

	describe("the author the pointer rests on", () => {
		it("is none until the pointer rests on a run", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(column.pointed).toBeNull();
		});

		it("is the one who wrote the run the pointer rests on", async () => {
			const column = blameColumn();
			await column.open(FILE);

			column.point(ANA.name);

			expect(column.pointed).toBe(ANA.name);
		});

		it("is none once the pointer leaves the runs", async () => {
			const column = blameColumn();
			await column.open(FILE);
			column.point(ANA.name);

			column.point(null);

			expect(column.pointed).toBeNull();
		});

		it("is none once the column closes", async () => {
			const column = blameColumn();
			await column.open(FILE);
			column.point(ANA.name);

			column.close();

			expect(column.pointed).toBeNull();
		});
	});

	describe("an author's color", () => {
		it("differs from the color of every other author of the file", async () => {
			const column = blameColumn();

			await column.open(FILE);

			const colors = [ANA, BO, CY].map(({ name }) => column.colorOf(name));
			expect(colors).not.toContain(undefined);
			expect(new Set(colors).size).toBe(3);
		});

		it("holds from one file to the next", async () => {
			const hunk = { ...FILE.hunks[0], lines: [ADDED] };
			const column = blameColumn();
			await column.open(FILE);
			const amongOthers = column.colorOf(ANA.name);

			await column.open({ ...FILE, hunks: [hunk] });

			expect(column.colorOf(ANA.name)).toBe(amongOthers);
		});
	});

	describe("status", () => {
		it("is closed until the column opens", () => {
			expect(blameColumn().status).toEqual({ kind: "closed" });
		});

		it("is loading while the column reads who last changed the lines", () => {
			const column = blameColumn();
			authors.hold();

			void column.open(FILE);

			expect(column.status).toEqual({ kind: "loading" });
		});

		it("is ready once the column has read who last changed the lines", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(column.status).toEqual({ kind: "ready" });
		});

		it("fails with git's message when the column cannot read the lines", async () => {
			const column = blameColumn();
			authors.failOn(11, "fatal: no such ref");

			await column.open(FILE);

			expect(column.status).toEqual({
				kind: "failed",
				message: "fatal: no such ref",
				listRefused: false,
			});
		});

		it("fails saying git refused an ignore list where it did", async () => {
			const column = blameColumn();
			authors.refuseListOn(
				11,
				"fatal: could not open object name list: .git-blame-ignore-revs",
			);

			await column.open(FILE);

			expect(column.status).toEqual({
				kind: "failed",
				message:
					"fatal: could not open object name list: .git-blame-ignore-revs",
				listRefused: true,
			});
		});

		it("is closed again once the column closes", async () => {
			const column = blameColumn();
			await column.open(FILE);

			column.close();

			expect(column.status).toEqual({ kind: "closed" });
		});
	});

	describe("when a read answers after the column moved on", () => {
		it("stays closed once the column has closed", async () => {
			const column = blameColumn();
			authors.hold();
			const opening = column.open(FILE);
			column.close();

			authors.release();
			await opening;

			expect(column.status).toEqual({ kind: "closed" });
		});

		it("shows no failure once the column has closed", async () => {
			const column = blameColumn();
			authors.failOn(11, "fatal: no such ref");
			authors.hold();
			const opening = column.open(FILE);
			column.close();

			authors.release();
			await opening;

			expect(column.status).toEqual({ kind: "closed" });
		});
	});

	describe("in the staged diff", () => {
		beforeEach(() => {
			sides = { before: HEAD, after: INDEX };
			authors.seedAt(HEAD, 10, BO);
			authors.seedAt(HEAD, 11, CY);
			authors.seedAt(HEAD, 12, BO);
			authors.seedAt(INDEX, 10, BO);
			authors.seedAt(INDEX, 11, STAGED);
			authors.seedAt(INDEX, 12, STAGED);
			authors.seedAt(INDEX, 13, BO);
		});

		it("names the staged lines no commit holds as one uncommitted run", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(
				column.cells([
					{ line: ADDED, side: "new" },
					{ line: ADDED_NEXT, side: "new" },
				]),
			).toEqual([
				{ kind: "start", change: STAGED },
				{ kind: "continued", change: STAGED },
			]);
		});
	});

	describe("in the unstaged diff", () => {
		beforeEach(() => {
			sides = { before: INDEX, after: WORKING_TREE };
			authors.seedAt(INDEX, 10, STAGED);
			authors.seedAt(INDEX, 11, CY);
			authors.seedAt(INDEX, 12, BO);
			authors.seedAt(WORKING_TREE, 10, STAGED);
			authors.seedAt(WORKING_TREE, 11, UNSTAGED);
			authors.seedAt(WORKING_TREE, 12, UNSTAGED);
			authors.seedAt(WORKING_TREE, 13, BO);
		});

		it("names the lines the unstaged change wrote as one run", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(
				column.cells([
					{ line: ADDED, side: "new" },
					{ line: ADDED_NEXT, side: "new" },
				]),
			).toEqual([
				{ kind: "start", change: UNSTAGED },
				{ kind: "continued", change: UNSTAGED },
			]);
		});

		it("starts a run where the change moves from the staged to the unstaged one", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(
				column.cells([
					{ line: CONTEXT_BEFORE, side: "new" },
					{ line: ADDED, side: "new" },
				]),
			).toEqual([
				{ kind: "start", change: STAGED },
				{ kind: "start", change: UNSTAGED },
			]);
		});

		it("reads each side once, over the lines it shows", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(authors.asked).toEqual([
				spanOf(INDEX, 10, 12),
				spanOf(WORKING_TREE, 10, 13),
			]);
		});
	});

	describe("in a file shown whole", () => {
		const TOP = shownWhole(1);
		const MIDDLE = shownWhole(2);
		const BOTTOM = shownWhole(3);
		const WHOLE: FileDiff = {
			...FILE,
			hunks: [
				{
					header: "@@ -1,3 +1,3 @@",
					old_start: 1,
					old_lines: 3,
					new_start: 1,
					new_lines: 3,
					lines: [TOP, MIDDLE, BOTTOM],
				},
			],
		};

		function shownWhole(line: number): DiffLine {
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
				before: WORKING_TREE,
				after: WORKING_TREE,
			};
			authors.seedAt(WORKING_TREE, 1, UNSTAGED);
			authors.seedAt(WORKING_TREE, 2, BO);
			authors.seedAt(WORKING_TREE, 3, STAGED);
		});

		it("names each line's change as the working tree holds it", async () => {
			const column = blameColumn();

			await column.open(WHOLE);

			expect(
				column.cells([
					{ line: TOP, side: "new" },
					{ line: MIDDLE, side: "new" },
					{ line: BOTTOM, side: "new" },
				]),
			).toEqual([
				{ kind: "start", change: UNSTAGED },
				{ kind: "start", change: BO },
				{ kind: "start", change: STAGED },
			]);
		});

		it("reads the working tree once, over the lines both halves show", async () => {
			const column = blameColumn();

			await column.open(WHOLE);

			expect(authors.asked).toEqual([spanOf(WORKING_TREE, 1, 3)]);
		});
	});

	describe("when one side of the diff shows no file", () => {
		beforeEach(() => {
			sides = {
				before: { type: "empty" },
				after: COMMIT_DIFF.after,
			};
		});

		it("shows nothing beside the rows read from that side", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(
				column.cells([
					{ line: REMOVED, side: "old" },
					{ line: ADDED, side: "new" },
				]),
			).toEqual([{ kind: "none" }, { kind: "start", change: ANA }]);
		});

		it("reads nothing from that side", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(authors.asked).toEqual([spanOf(COMMIT_DIFF.after, 10, 13)]);
		});
	});
});

describe("inlineShownLines", () => {
	const FILE = "src/backoff.ts";

	it("reads a removed line before the change and an added one after it", () => {
		const rows = [makeLineRow(FILE, REMOVED), makeLineRow(FILE, ADDED)];

		const shown = inlineShownLines(rows, FILE);

		expect(shown).toEqual([
			{ line: REMOVED, side: "old" },
			{ line: ADDED, side: "new" },
		]);
	});

	it("reads an unchanged line after the change", () => {
		const shown = inlineShownLines([makeLineRow(FILE, CONTEXT_BEFORE)], FILE);

		expect(shown).toEqual([{ line: CONTEXT_BEFORE, side: "new" }]);
	});

	it("holds no line for a row of another file", () => {
		const shown = inlineShownLines([makeLineRow("src/other.ts", ADDED)], FILE);

		expect(shown).toEqual([null]);
	});

	it("holds no line for a row that shows no line", () => {
		const header = {
			kind: "hunk-header",
			path: FILE,
			hunkIndex: 0,
			header: "@@ -10,2 +10,2 @@",
		} as const;

		const shown = inlineShownLines([header], FILE);

		expect(shown).toEqual([null]);
	});
});

describe("splitShownLines", () => {
	const pair = (left: DiffLine | null, right: DiffLine | null): DiffRow => ({
		kind: "pair",
		path: FILE.path,
		hunkIndex: 0,
		row: {
			left: left && { line: left, lineIndex: 0 },
			right: right && { line: right, lineIndex: 0 },
		},
		leftColumns: 0,
		rightColumns: 0,
		markerLeft: null,
		markerRight: null,
	});

	it("reads an unchanged line once, after the change", () => {
		const shown = splitShownLines(
			[pair(CONTEXT_BEFORE, CONTEXT_BEFORE)],
			FILE.path,
		);

		expect(shown).toEqual({
			unchanged: [{ line: CONTEXT_BEFORE, side: "new" }],
			old: [null],
			new: [null],
		});
	});

	it("reads each half of a changed line on its own side", () => {
		const shown = splitShownLines([pair(REMOVED, ADDED)], FILE.path);

		expect(shown).toEqual({
			unchanged: [null],
			old: [{ line: REMOVED, side: "old" }],
			new: [{ line: ADDED, side: "new" }],
		});
	});

	it("reads only the half a line fills where the other holds none", () => {
		const shown = splitShownLines([pair(null, ADDED_NEXT)], FILE.path);

		expect(shown).toEqual({
			unchanged: [null],
			old: [null],
			new: [{ line: ADDED_NEXT, side: "new" }],
		});
	});

	it("holds no line for a row of another file", () => {
		const shown = splitShownLines([pair(REMOVED, ADDED)], "src/other.ts");

		expect(shown).toEqual({ unchanged: [null], old: [null], new: [null] });
	});
});
