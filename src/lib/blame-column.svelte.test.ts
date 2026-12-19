import { beforeEach, describe, expect, it } from "vitest";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../__tests__/helpers/fake-line-authors.js";
import { BlameColumn } from "./blame-column.svelte.js";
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
		authors.seedAt(PARENT, 10, BO);
		authors.seedAt(PARENT, 11, CY);
		authors.seedAt(PARENT, 12, BO);
		authors.seedAt(SHOWN, 10, BO);
		authors.seedAt(SHOWN, 11, ANA);
		authors.seedAt(SHOWN, 12, ANA);
		authors.seedAt(SHOWN, 13, BO);
	});

	it("names the author on the first row of a run and continues it on the rest", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(
			column.cells(FILE, [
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
			column.cells(FILE, [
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
		authors.seedAt(PARENT, 11, BO);

		await column.open(FILE);

		expect(
			column.cells(FILE, [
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

		expect(column.cells(FILE, [{ line: REMOVED, side: "old" }])).toEqual([
			{ kind: "start", author: CY },
		]);
	});

	it("reads each side once, over the lines the file shows on it", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(authors.askedSpans).toEqual([
			{ commit: PARENT, path: "src/backoff.ts", first: 10, last: 12 },
			{ commit: SHOWN, path: "src/backoff.ts", first: 10, last: 13 },
		]);
	});

	it("shows nothing beside a row that holds no line and starts a run after it", async () => {
		const column = blameColumn();

		await column.open(FILE);

		expect(
			column.cells(FILE, [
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

		expect(
			column.cells(FILE, [{ line: CONTEXT_FURTHER_ON, side: "new" }]),
		).toEqual([{ kind: "none" }]);
	});

	it("shows nothing while the column reads", () => {
		const column = blameColumn();
		authors.hold();

		void column.open(FILE);

		expect(column.cells(FILE, [{ line: ADDED, side: "new" }])).toEqual([
			{ kind: "none" },
		]);
	});

	it("forgets what it read once it closes", async () => {
		const column = blameColumn();
		await column.open(FILE);
		authors.hold();

		column.close();
		void column.open(FILE);

		expect(column.cells(FILE, [{ line: ADDED, side: "new" }])).toEqual([
			{ kind: "none" },
		]);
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
				column.cells(FILE, [
					{ line: REMOVED, side: "old" },
					{ line: ADDED, side: "new" },
				]),
			).toEqual([{ kind: "start", author: CY }, { kind: "none" }]);
		});

		it("reads nothing from that side", async () => {
			const column = blameColumn();

			await column.open(FILE);

			expect(authors.askedSpans).toEqual([
				{ commit: PARENT, path: "src/backoff.ts", first: 10, last: 12 },
			]);
		});
	});
});
