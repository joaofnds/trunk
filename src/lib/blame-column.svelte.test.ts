import { beforeEach, describe, expect, it } from "vitest";
import { makeLineRow } from "../__tests__/helpers/factories.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../__tests__/helpers/fake-line-authors.js";
import { BlameColumn, inlineShownLines } from "./blame-column.svelte.js";
import type { DiffSides } from "./blame-target.js";
import type { DiffLine, FileDiff } from "./types.js";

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
};
const REMOVED: DiffLine = {
	origin: "Delete",
	content: "retry(1000)",
	old_lineno: 11,
	new_lineno: null,
	spans: [],
};
const ADDED: DiffLine = {
	origin: "Add",
	content: "retry(2500)",
	old_lineno: null,
	new_lineno: 11,
	spans: [],
};
const ADDED_NEXT: DiffLine = {
	origin: "Add",
	content: "backOff()",
	old_lineno: null,
	new_lineno: 12,
	spans: [],
};
const CONTEXT_AFTER: DiffLine = {
	origin: "Context",
	content: "return result;",
	old_lineno: 12,
	new_lineno: 13,
	spans: [],
};
const CONTEXT_FURTHER_ON: DiffLine = {
	origin: "Context",
	content: "export { retry };",
	old_lineno: 40,
	new_lineno: 41,
	spans: [],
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

describe("BlameColumn", () => {
	let authors: FakeLineAuthors;
	let sides: DiffSides;

	function blameColumn(): BlameColumn {
		return new BlameColumn({ authors, sides: () => sides });
	}

	beforeEach(() => {
		authors = new FakeLineAuthors();
		sides = COMMIT_DIFF;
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
			{ kind: "start", author: ANA },
			{ kind: "continued", author: ANA },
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
			{ kind: "start", author: BO },
			{ kind: "start", author: ANA },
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
			{ kind: "start", author: BO },
			{ kind: "start", author: BO },
		]);
	});

	it("credits a removed row in the version before the change", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(column.cells([{ line: REMOVED, side: "old" }])).toEqual([
			{ kind: "start", author: CY },
		]);
	});

	it("reads each side once, over the lines the file shows on it", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(authors.askedSpans).toEqual([
			{ rev: COMMIT_DIFF.before, path: "src/backoff.ts", first: 10, last: 12 },
			{ rev: COMMIT_DIFF.after, path: "src/backoff.ts", first: 10, last: 13 },
		]);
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
			{ kind: "start", author: ANA },
			{ kind: "none" },
			{ kind: "start", author: ANA },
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

	describe("the commit the pointer rests on", () => {
		it("is none until the pointer rests on a run", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(column.pointed).toBeNull();
		});

		it("is the commit of the run the pointer rests on", async () => {
			const column = blameColumn();
			await column.open(FILE);

			column.point(ANA.commit);

			expect(column.pointed).toBe(ANA.commit);
		});

		it("is none once the pointer leaves the runs", async () => {
			const column = blameColumn();
			await column.open(FILE);
			column.point(ANA.commit);

			column.point(null);

			expect(column.pointed).toBeNull();
		});

		it("is none once the column closes", async () => {
			const column = blameColumn();
			await column.open(FILE);
			column.point(ANA.commit);

			column.close();

			expect(column.pointed).toBeNull();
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

	describe("when one side of the diff holds no commit", () => {
		beforeEach(() => {
			sides = { before: COMMIT_DIFF.before, after: { type: "workingTree" } };
		});

		it("shows nothing beside the rows read from that side", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(
				column.cells([
					{ line: REMOVED, side: "old" },
					{ line: ADDED, side: "new" },
				]),
			).toEqual([{ kind: "start", author: CY }, { kind: "none" }]);
		});

		it("reads nothing from that side", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(authors.askedSpans).toEqual([
				{
					rev: COMMIT_DIFF.before,
					path: "src/backoff.ts",
					first: 10,
					last: 12,
				},
			]);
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
			hunkIdx: 0,
			header: "@@ -10,2 +10,2 @@",
		} as const;

		const shown = inlineShownLines([header], FILE);

		expect(shown).toEqual([null]);
	});
});
