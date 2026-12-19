import { describe, expect, it } from "vitest";
import {
	charactersHistoryOf,
	creditSource,
	inlineSide,
	lineHistoryOf,
	spanHistoryOf,
} from "./blame-target.js";
import type { DiffHunk, DiffLine, FileDiff } from "./types.js";

const SHOWN = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const HEAD = "facade0000000000000000000000000000000000";
const COMMIT_DIFF = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: SHOWN },
	afterIsLocalWork: false,
} as const;
const STAGED = {
	before: { type: "head" },
	after: { type: "index" },
	afterIsLocalWork: false,
} as const;
const UNSTAGED = {
	before: { type: "index" },
	after: { type: "workingTree" },
	afterIsLocalWork: false,
} as const;
/** A stash or a review's snapshot, which keeps local work as a commit. */
const LOCAL_WORK_DIFF = { ...COMMIT_DIFF, afterIsLocalWork: true } as const;
/** A file shown whole, as the working tree holds it. */
const CURRENT_FILE = {
	before: { type: "workingTree" },
	after: { type: "workingTree" },
	afterIsLocalWork: false,
} as const;
/** HEAD where the index holds the file as HEAD does. */
const HEAD_AS_INDEX = { head: HEAD, staged: null };

function file(overrides: Partial<FileDiff> = {}): FileDiff {
	return {
		path: "src/backoff.ts",
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
		...overrides,
	};
}

function line(
	origin: DiffLine["origin"],
	old_lineno: number | null,
	new_lineno: number | null,
): DiffLine {
	return { origin, content: "retry(2500)", old_lineno, new_lineno, spans: [] };
}

/** HEAD where the index stages `hunks` to the file. */
function headStaging(...hunks: DiffHunk[]) {
	return { head: HEAD, staged: file({ hunks }) };
}

/** A hunk, its range numbered as git's header numbers it. */
function hunk(
	old: [start: number, count: number],
	added: [start: number, count: number],
	lines: DiffLine[],
): DiffHunk {
	return {
		header: "",
		old_start: old[0],
		old_lines: old[1],
		new_start: added[0],
		new_lines: added[1],
		lines,
	};
}

describe("creditSource", () => {
	it("credits an added line in the commit shown, at its new path and line", () => {
		const added = line("Add", null, 12);

		expect(creditSource(COMMIT_DIFF, file(), added, inlineSide(added))).toEqual(
			{
				kind: "blame",
				rev: COMMIT_DIFF.after,
				path: "src/backoff.ts",
				line: 12,
			},
		);
	});

	it("credits a removed line in the version before, at the path it had there", () => {
		const removed = line("Delete", 9, null);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(
			creditSource(COMMIT_DIFF, renamed, removed, inlineSide(removed)),
		).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			line: 9,
		});
	});

	it("credits a removed line of a file that kept its name at that name", () => {
		const removed = line("Delete", 9, null);

		expect(
			creditSource(COMMIT_DIFF, file(), removed, inlineSide(removed)),
		).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: "src/backoff.ts",
			line: 9,
		});
	});

	it("credits an unchanged line in the unified layout after the change", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			creditSource(COMMIT_DIFF, file(), unchanged, inlineSide(unchanged)),
		).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.after,
			path: "src/backoff.ts",
			line: 5,
		});
	});

	it("credits an unchanged line on the old half of a split before the change", () => {
		const unchanged = line("Context", 4, 5);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(creditSource(COMMIT_DIFF, renamed, unchanged, "old")).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: "src/retry.ts",
			line: 4,
		});
	});

	it("names a path git holds as bytes by those bytes", () => {
		const added = line("Add", null, 1);
		const bytes = [0x63, 0x61, 0x66, 0xe9];

		expect(
			creditSource(
				COMMIT_DIFF,
				file({ path: "caf\\351", path_bytes: bytes }),
				added,
				"new",
			),
		).toEqual({ kind: "blame", rev: COMMIT_DIFF.after, path: bytes, line: 1 });
	});

	it("names the old path of a renamed file by its bytes where git holds it as bytes", () => {
		const removed = line("Delete", 2, null);
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const renamed = file({
			status: "Renamed",
			old_path: "caf\\351",
			old_path_bytes: bytes,
		});

		expect(creditSource(COMMIT_DIFF, renamed, removed, "old")).toEqual({
			kind: "blame",
			rev: COMMIT_DIFF.before,
			path: bytes,
			line: 2,
		});
	});

	describe("when the side has no commit to blame", () => {
		it("credits nothing before a root commit", () => {
			const removed = line("Delete", 1, null);
			const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

			expect(creditSource(rootDiff, file(), removed, "old")).toBeNull();
		});

		it("credits nothing in a file shown whole before what the working tree changes in it is read", () => {
			const unchanged = line("Context", 4, 4);

			expect(creditSource(CURRENT_FILE, file(), unchanged, "new")).toBeNull();
		});
	});

	describe("in a file shown whole", () => {
		/** The working tree's change to the file, which adds its first two lines. */
		const ADDS_TWO_ABOVE = {
			unstaged: file({
				hunks: [
					hunk([0, 0], [1, 2], [line("Add", null, 1), line("Add", null, 2)]),
				],
			}),
		};

		it("credits a line where the index holds it, where the working tree holds the file as the index does", () => {
			const shown = line("Context", 4, 4);

			expect(
				creditSource(CURRENT_FILE, file(), shown, "new", { unstaged: null }),
			).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 4,
			});
		});

		it("credits a line where the index holds it, past the lines the working tree added", () => {
			const shown = line("Context", 5, 5);

			expect(
				creditSource(CURRENT_FILE, file(), shown, "new", ADDS_TWO_ABOVE),
			).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 3,
			});
		});

		it("reads a line the working tree added as unstaged", () => {
			const shown = line("Context", 2, 2);

			expect(
				creditSource(CURRENT_FILE, file(), shown, "new", ADDS_TWO_ABOVE),
			).toEqual({ kind: "unstaged", line: 2 });
		});
	});

	describe("in the staged diff", () => {
		it("credits a removed line in the version HEAD names", () => {
			const removed = line("Delete", 9, null);

			expect(creditSource(STAGED, file(), removed, "old")).toEqual({
				kind: "blame",
				rev: { type: "head" },
				path: "src/backoff.ts",
				line: 9,
			});
		});

		it("credits an added line in the index", () => {
			const added = line("Add", null, 12);

			expect(creditSource(STAGED, file(), added, "new")).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 12,
			});
		});
	});

	describe("in the unstaged diff", () => {
		it("credits a removed line in the index", () => {
			const removed = line("Delete", 9, null);

			expect(creditSource(UNSTAGED, file(), removed, "old")).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 9,
			});
		});

		it("reads an added line as unstaged, since only the working tree holds it", () => {
			const added = line("Add", null, 3);

			expect(creditSource(UNSTAGED, file(), added, "new")).toEqual({
				kind: "unstaged",
				line: 3,
			});
		});

		it("credits an unchanged line where the index holds it", () => {
			const unchanged = line("Context", 4, 6);

			expect(creditSource(UNSTAGED, file(), unchanged, "new")).toEqual({
				kind: "blame",
				rev: { type: "index" },
				path: "src/backoff.ts",
				line: 4,
			});
		});
	});

	it("credits nothing on the marker for a missing final newline", () => {
		const marker = line("NoNewline", null, null);

		expect(creditSource(COMMIT_DIFF, file(), marker, "new")).toBeNull();
	});
});

describe("lineHistoryOf", () => {
	it("follows added and unchanged lines from the commit shown, at their new numbers", () => {
		const selected = [line("Context", 11, 12), line("Add", null, 13)];

		expect(lineHistoryOf(COMMIT_DIFF, file(), selected)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 12, last: 13 },
		});
	});

	it("follows unchanged lines from the commit shown", () => {
		const selected = [line("Context", 11, 12)];

		expect(lineHistoryOf(COMMIT_DIFF, file(), selected)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 12, last: 12 },
		});
	});

	it("follows lines the change removed from the version before, at the path they had there", () => {
		const selected = [line("Delete", 9, null), line("Delete", 10, null)];
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(lineHistoryOf(COMMIT_DIFF, renamed, selected)).toEqual({
			commit: PARENT,
			path: "src/retry.ts",
			lines: { first: 9, last: 10 },
		});
	});

	it("follows the lines a change both removed and added where the change left them", () => {
		const selected = [line("Delete", 9, null), line("Add", null, 9)];

		expect(lineHistoryOf(COMMIT_DIFF, file(), selected)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 9, last: 9 },
		});
	});

	it("names a path git holds as bytes by its key", () => {
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const named = file({ path: "caf\\351", path_bytes: bytes });

		expect(lineHistoryOf(COMMIT_DIFF, named, [line("Add", null, 1)])).toEqual({
			commit: SHOWN,
			path: `caf\\351\0${JSON.stringify(bytes)}`,
			lines: { first: 1, last: 1 },
		});
	});

	it("names the old path of a renamed file by its key where git holds it as bytes", () => {
		const bytes = [0x63, 0x61, 0x66, 0xe9];
		const renamed = file({
			status: "Renamed",
			old_path: "caf\\351",
			old_path_bytes: bytes,
		});

		expect(
			lineHistoryOf(COMMIT_DIFF, renamed, [line("Delete", 2, null)]),
		).toEqual({
			commit: PARENT,
			path: `caf\\351\0${JSON.stringify(bytes)}`,
			lines: { first: 2, last: 2 },
		});
	});

	describe("in the staged diff", () => {
		/** HEAD alone, since the diff shown is the change the index stages. */
		const AT_HEAD = { head: HEAD };

		it("follows unchanged lines from the commit HEAD names, at their numbers there", () => {
			const selected = [line("Context", 4, 5)];

			expect(lineHistoryOf(STAGED, file(), selected, AT_HEAD)).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 4, last: 4 },
			});
		});

		it("follows lines the index removed from the commit HEAD names", () => {
			const selected = [line("Delete", 9, null), line("Delete", 10, null)];

			expect(lineHistoryOf(STAGED, file(), selected, AT_HEAD)).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 9, last: 10 },
			});
		});

		it("follows the lines a staged change replaced, since no commit holds their replacement", () => {
			const selected = [line("Delete", 9, null), line("Add", null, 9)];

			expect(lineHistoryOf(STAGED, file(), selected, AT_HEAD)).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 9, last: 9 },
			});
		});

		it("opens no history for lines only the index holds", () => {
			const selected = [line("Add", null, 3)];

			expect(lineHistoryOf(STAGED, file(), selected, AT_HEAD)).toBe(
				"uncommitted",
			);
		});
	});

	describe("in the unstaged diff", () => {
		it("follows unchanged lines from the commit HEAD names where the index holds the file as HEAD does", () => {
			const selected = [line("Context", 4, 6)];

			expect(lineHistoryOf(UNSTAGED, file(), selected, HEAD_AS_INDEX)).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 4, last: 4 },
			});
		});

		it("places lines of the index in HEAD past the lines the index added", () => {
			const head = headStaging(
				hunk([1, 0], [2, 2], [line("Add", null, 2), line("Add", null, 3)]),
			);

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Context", 5, 5)], head),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 3, last: 3 },
			});
		});

		it("places lines of the index in HEAD past the lines the index removed", () => {
			const head = headStaging(
				hunk(
					[5, 2],
					[4, 0],
					[line("Delete", 5, null), line("Delete", 6, null)],
				),
			);

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Context", 5, 5)], head),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 7, last: 7 },
			});
		});

		it("keeps a line before a removal in the index where HEAD holds it", () => {
			const head = headStaging(
				hunk(
					[5, 2],
					[4, 0],
					[line("Delete", 5, null), line("Delete", 6, null)],
				),
			);

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Context", 4, 4)], head),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 4, last: 4 },
			});
		});

		it("follows lines the working tree removed from where HEAD holds them", () => {
			const head = headStaging(hunk([0, 0], [1, 1], [line("Add", null, 1)]));

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Delete", 9, null)], head),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 8, last: 8 },
			});
		});

		it("follows the lines of a file the index renamed from the path HEAD holds", () => {
			const head = {
				head: HEAD,
				staged: file({ status: "Renamed", old_path: "src/retry.ts" }),
			};

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Context", 4, 4)], head),
			).toEqual({
				commit: HEAD,
				path: "src/retry.ts",
				lines: { first: 4, last: 4 },
			});
		});

		it("places a line the index kept inside its change where HEAD holds it", () => {
			const head = headStaging(
				hunk(
					[1, 2],
					[1, 3],
					[line("Context", 1, 1), line("Add", null, 2), line("Context", 2, 3)],
				),
			);

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Context", 3, 5)], head),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 2, last: 2 },
			});
		});

		it("opens no history for a line the index added", () => {
			const head = headStaging(hunk([1, 0], [2, 1], [line("Add", null, 2)]));

			expect(
				lineHistoryOf(UNSTAGED, file(), [line("Context", 2, 2)], head),
			).toBe("uncommitted");
		});

		it("opens no history for lines only the working tree holds", () => {
			const selected = [line("Add", null, 3)];

			expect(lineHistoryOf(UNSTAGED, file(), selected, HEAD_AS_INDEX)).toBe(
				"uncommitted",
			);
		});
	});

	describe("in a file shown whole", () => {
		/** HEAD where the index adds the file's second line, and the working
		 *  tree adds its first two above that. */
		const LAYERED = {
			...headStaging(hunk([1, 0], [2, 1], [line("Add", null, 2)])),
			unstaged: file({
				hunks: [
					hunk([0, 0], [1, 2], [line("Add", null, 1), line("Add", null, 2)]),
				],
			}),
		};

		it("follows a line from where HEAD holds it where the index and the working tree hold the file as HEAD does", () => {
			const layers = { ...HEAD_AS_INDEX, unstaged: null };

			expect(
				lineHistoryOf(CURRENT_FILE, file(), [line("Context", 3, 3)], layers),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 3, last: 3 },
			});
		});

		it("follows a line from where HEAD holds it, past the lines the index and the working tree added", () => {
			expect(
				lineHistoryOf(CURRENT_FILE, file(), [line("Context", 6, 6)], LAYERED),
			).toEqual({
				commit: HEAD,
				path: "src/backoff.ts",
				lines: { first: 3, last: 3 },
			});
		});

		it("opens none for a line only the working tree holds", () => {
			expect(
				lineHistoryOf(CURRENT_FILE, file(), [line("Context", 2, 2)], LAYERED),
			).toBe("uncommitted");
		});

		it("opens none for a line the index added", () => {
			expect(
				lineHistoryOf(CURRENT_FILE, file(), [line("Context", 4, 4)], LAYERED),
			).toBe("uncommitted");
		});
	});

	describe("opens no history", () => {
		it("before a root commit", () => {
			const rootDiff = { ...COMMIT_DIFF, before: { type: "empty" } } as const;

			expect(lineHistoryOf(rootDiff, file(), [line("Delete", 1, null)])).toBe(
				"uncommitted",
			);
		});

		it("until HEAD is read", () => {
			expect(lineHistoryOf(STAGED, file(), [line("Context", 3, 3)])).toBe(
				"unread",
			);
		});

		it("for a line of the index until HEAD is read", () => {
			const selected = [line("Context", 3, 3)];

			expect(lineHistoryOf(UNSTAGED, file(), selected, { staged: null })).toBe(
				"unread",
			);
		});

		it("in a file shown whole until what the working tree changes in it is read", () => {
			const selected = [line("Context", 3, 3)];

			expect(lineHistoryOf(CURRENT_FILE, file(), selected, HEAD_AS_INDEX)).toBe(
				"unread",
			);
		});

		it("for a selection that holds no numbered line", () => {
			const marker = line("NoNewline", null, null);

			expect(lineHistoryOf(COMMIT_DIFF, file(), [marker])).toBe("uncommitted");
		});
	});

	describe("of local work kept as a commit", () => {
		it("follows unchanged lines from the commit below it, at their numbers there", () => {
			const selected = [line("Context", 11, 12)];

			expect(lineHistoryOf(LOCAL_WORK_DIFF, file(), selected)).toEqual({
				commit: PARENT,
				path: "src/backoff.ts",
				lines: { first: 11, last: 11 },
			});
		});

		it("follows the unchanged lines of a selection past the lines only it holds", () => {
			const selected = [line("Context", 11, 12), line("Add", null, 13)];

			expect(lineHistoryOf(LOCAL_WORK_DIFF, file(), selected)).toEqual({
				commit: PARENT,
				path: "src/backoff.ts",
				lines: { first: 11, last: 11 },
			});
		});

		it("follows unchanged lines of a file it renamed from the path the commit below holds", () => {
			const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

			expect(
				lineHistoryOf(LOCAL_WORK_DIFF, renamed, [line("Context", 11, 12)]),
			).toEqual({
				commit: PARENT,
				path: "src/retry.ts",
				lines: { first: 11, last: 11 },
			});
		});

		it("opens no history for lines only it holds", () => {
			const selected = [line("Add", null, 12), line("Add", null, 13)];

			expect(lineHistoryOf(LOCAL_WORK_DIFF, file(), selected)).toBe(
				"uncommitted",
			);
		});
	});
});

describe("charactersHistoryOf", () => {
	const NUMBER = { from: 6, to: 10 };

	it("follows characters of an added line from the commit shown, on the line without its break", () => {
		const added = { ...line("Add", null, 12), content: "retry(2500)\n" };

		expect(
			charactersHistoryOf(COMMIT_DIFF, file(), added, "new", NUMBER),
		).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			characters: { line: 12, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of a removed line from the version before, at the path it had there", () => {
		const removed = line("Delete", 9, null);
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(
			charactersHistoryOf(COMMIT_DIFF, renamed, removed, "old", NUMBER),
		).toEqual({
			commit: PARENT,
			path: "src/retry.ts",
			characters: { line: 9, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of an unchanged line on the side they were selected on", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			charactersHistoryOf(COMMIT_DIFF, file(), unchanged, "old", NUMBER),
		).toEqual({
			commit: PARENT,
			path: "src/backoff.ts",
			characters: { line: 4, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of a line the index holds as HEAD does from the commit HEAD names it", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			charactersHistoryOf(STAGED, file(), unchanged, "new", NUMBER, {
				head: HEAD,
			}),
		).toEqual({
			commit: HEAD,
			path: "src/backoff.ts",
			characters: { line: 4, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of a line the working tree holds from where HEAD holds it", () => {
		const head = headStaging(
			hunk([1, 0], [2, 2], [line("Add", null, 2), line("Add", null, 3)]),
		);
		const unchanged = line("Context", 5, 7);

		expect(
			charactersHistoryOf(UNSTAGED, file(), unchanged, "new", NUMBER, head),
		).toEqual({
			commit: HEAD,
			path: "src/backoff.ts",
			characters: { line: 3, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows characters of a line shown whole from where HEAD holds it", () => {
		const layers = {
			...HEAD_AS_INDEX,
			unstaged: file({
				hunks: [hunk([0, 0], [1, 1], [line("Add", null, 1)])],
			}),
		};

		expect(
			charactersHistoryOf(
				CURRENT_FILE,
				file(),
				line("Context", 5, 5),
				"new",
				NUMBER,
				layers,
			),
		).toEqual({
			commit: HEAD,
			path: "src/backoff.ts",
			characters: { line: 4, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	describe("opens no history", () => {
		it("in a version no commit holds yet", () => {
			expect(
				charactersHistoryOf(
					STAGED,
					file(),
					line("Add", null, 3),
					"new",
					NUMBER,
					{ head: HEAD },
				),
			).toBe("uncommitted");
		});

		it("for a line with no number on the side selected", () => {
			const marker = line("NoNewline", null, null);

			expect(
				charactersHistoryOf(COMMIT_DIFF, file(), marker, "new", NUMBER),
			).toBe("uncommitted");
		});
	});
	it("follows characters of an unchanged line local work keeps from the commit below it", () => {
		const unchanged = line("Context", 4, 5);

		expect(
			charactersHistoryOf(LOCAL_WORK_DIFF, file(), unchanged, "new", NUMBER),
		).toEqual({
			commit: PARENT,
			path: "src/backoff.ts",
			characters: { line: 4, text: "retry(2500)", from: 6, to: 10 },
		});
	});

	it("follows no characters of a line only local work holds", () => {
		const added = line("Add", null, 12);

		expect(
			charactersHistoryOf(LOCAL_WORK_DIFF, file(), added, "new", NUMBER),
		).toBe("uncommitted");
	});
});

describe("spanHistoryOf", () => {
	it("follows lines of the version after a change from the commit shown, whether or not the diff shows them", () => {
		const span = { first: 4, last: 9 };

		expect(spanHistoryOf(COMMIT_DIFF, file(), "new", span)).toEqual({
			commit: SHOWN,
			path: "src/backoff.ts",
			lines: { first: 4, last: 9 },
		});
	});

	it("follows lines of the version before a change from the commit before, at the path they had there", () => {
		const renamed = file({ status: "Renamed", old_path: "src/retry.ts" });

		expect(
			spanHistoryOf(COMMIT_DIFF, renamed, "old", { first: 2, last: 3 }),
		).toEqual({
			commit: PARENT,
			path: "src/retry.ts",
			lines: { first: 2, last: 3 },
		});
	});

	it("numbers lines of the version before a change as that version does, whatever the hunks add above them", () => {
		const shown = file({
			hunks: [
				hunk([1, 0], [2, 2], [line("Add", null, 2), line("Add", null, 3)]),
			],
		});

		expect(
			spanHistoryOf(COMMIT_DIFF, shown, "old", { first: 9, last: 10 }),
		).toEqual({
			commit: PARENT,
			path: "src/backoff.ts",
			lines: { first: 9, last: 10 },
		});
	});

	it("places lines of the working tree past the hunks shown where HEAD holds them", () => {
		const shown = file({
			hunks: [
				hunk([1, 0], [2, 2], [line("Add", null, 2), line("Add", null, 3)]),
			],
		});

		expect(
			spanHistoryOf(
				UNSTAGED,
				shown,
				"new",
				{ first: 5, last: 6 },
				HEAD_AS_INDEX,
			),
		).toEqual({
			commit: HEAD,
			path: "src/backoff.ts",
			lines: { first: 3, last: 4 },
		});
	});

	it("follows only the lines a commit holds of lines the working tree added to", () => {
		const shown = file({
			hunks: [
				hunk(
					[1, 1],
					[1, 3],
					[line("Context", 1, 1), line("Add", null, 2), line("Add", null, 3)],
				),
			],
		});

		expect(
			spanHistoryOf(
				UNSTAGED,
				shown,
				"new",
				{ first: 1, last: 3 },
				HEAD_AS_INDEX,
			),
		).toEqual({
			commit: HEAD,
			path: "src/backoff.ts",
			lines: { first: 1, last: 1 },
		});
	});

	it("opens no history for lines only the working tree holds", () => {
		const shown = file({
			hunks: [
				hunk([1, 0], [2, 2], [line("Add", null, 2), line("Add", null, 3)]),
			],
		});

		expect(
			spanHistoryOf(
				UNSTAGED,
				shown,
				"new",
				{ first: 2, last: 3 },
				HEAD_AS_INDEX,
			),
		).toBe("uncommitted");
	});
	it("follows lines of local work from the commit below it, past the lines it added", () => {
		const shown = file({
			hunks: [
				hunk([1, 0], [2, 2], [line("Add", null, 2), line("Add", null, 3)]),
			],
		});

		expect(
			spanHistoryOf(LOCAL_WORK_DIFF, shown, "new", { first: 4, last: 9 }),
		).toEqual({
			commit: PARENT,
			path: "src/backoff.ts",
			lines: { first: 2, last: 7 },
		});
	});
});
