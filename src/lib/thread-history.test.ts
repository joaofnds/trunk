import { describe, expect, it } from "vitest";
import { aThread } from "../__tests__/helpers/thread-fixture.js";
import {
	foundBefore,
	foundPinned,
	threadHistory,
	threadHistoryName,
} from "./thread-history.js";
import type { Anchor, ContentPin } from "./types.js";

const COMMIT = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";
const SHOWN = "beefed0000000000000000000000000000000000";

const ANCHOR: Anchor = {
	commit_oid: COMMIT,
	file_path: "src/backoff.ts",
	source: "Diff",
	side: "New",
	start_line: 4,
	end_line: 6,
};
const OLD: Anchor = { ...ANCHOR, side: "Old" };

const PIN: ContentPin = {
	file_path: "src/notes.ts",
	block: "const answer = 42;",
	ordinal: 0,
	start_line: 2,
	end_line: 3,
};
const PINNED = aThread({ content_pin: PIN, resolved_start_line: 2 });

function linesOn(
	side: { type: "commit"; oid: string } | { type: "workingTree" },
	path: string,
	lines: { first: number; last: number },
	shownId: string | null = null,
) {
	return {
		kind: "lines",
		shown: { side, path, lines, shownId, ignoreWhitespace: false },
	};
}

describe("threadHistory", () => {
	it("presses the lines a comment on a commit's change names on that commit", () => {
		expect(threadHistory(aThread({ anchor: ANCHOR }))).toEqual({
			read: "nothing",
			target: linesOn({ type: "commit", oid: COMMIT }, "src/backoff.ts", {
				first: 4,
				last: 6,
			}),
		});
	});

	it("presses the file a comment on a commit's whole file names on that commit", () => {
		const thread = aThread({ anchor: ANCHOR, whole_file: true });

		expect(threadHistory(thread)).toEqual({
			read: "nothing",
			target: {
				kind: "file",
				shown: {
					side: { type: "commit", oid: COMMIT },
					path: "src/backoff.ts",
				},
			},
		});
	});

	it("reads the parent of a commit whose lines the comment says it took out", () => {
		expect(threadHistory(aThread({ anchor: OLD }))).toEqual({
			read: "parent",
			asked: linesOn({ type: "commit", oid: COMMIT }, "src/backoff.ts", {
				first: 4,
				last: 6,
			}),
			place: { anchor: OLD, wholeFile: false },
		});
	});

	it("reads where the working tree holds the lines a current-file comment is on", () => {
		expect(threadHistory(PINNED)).toEqual({
			read: "pin",
			asked: linesOn({ type: "workingTree" }, PIN.file_path, {
				first: 2,
				last: 3,
			}),
			pin: PIN,
		});
	});

	it("presses the working tree's file a current-file comment on the whole file names", () => {
		expect(threadHistory({ ...PINNED, whole_file: true })).toEqual({
			read: "nothing",
			target: {
				kind: "file",
				shown: { side: { type: "workingTree" }, path: PIN.file_path },
			},
		});
	});

	it.each([
		["a commit's", aThread({ anchor: ANCHOR, stale: true }), ANCHOR.file_path],
		["the current file's", { ...PINNED, stale: true }, PIN.file_path],
	])(
		"presses the working tree's file where %s commented text changed since",
		(_, thread, path) => {
			expect(threadHistory(thread)).toEqual({
				read: "nothing",
				target: {
					kind: "file",
					shown: { side: { type: "workingTree" }, path },
				},
			});
		},
	);

	it("presses nothing for a comment on no file", () => {
		expect(threadHistory(aThread())).toBeNull();
	});
});

describe("threadHistoryName", () => {
	it.each([
		["Line history", aThread({ anchor: ANCHOR })],
		["Line history", PINNED],
		["File history", aThread({ anchor: ANCHOR, whole_file: true })],
		["File history", { ...PINNED, stale: true }],
		[null, aThread()],
	])("calls it %s", (name, thread) => {
		expect(threadHistoryName(thread)).toBe(name);
	});
});

describe("foundBefore", () => {
	it("presses lines a commit took out on its parent, at the path the anchor names", () => {
		expect(foundBefore({ anchor: OLD, wholeFile: false }, PARENT)).toEqual(
			linesOn({ type: "commit", oid: PARENT }, "src/backoff.ts", {
				first: 4,
				last: 6,
			}),
		);
	});

	it("says no commit before a root commit holds the lines it took out", () => {
		expect(foundBefore({ anchor: OLD, wholeFile: false }, null)).toEqual({
			status: "failed",
			message: "No commit before this one holds these lines.",
		});
	});
});

describe("foundPinned", () => {
	it("presses the lines the read found, on the version it read", () => {
		const located = {
			status: "found",
			first: 7,
			last: 8,
			shownId: SHOWN,
		} as const;

		expect(foundPinned(PIN, located)).toEqual(
			linesOn(
				{ type: "workingTree" },
				PIN.file_path,
				{ first: 7, last: 8 },
				SHOWN,
			),
		);
	});

	it("says the text changed since the comment where the file no longer holds it", () => {
		expect(foundPinned(PIN, { status: "gone" })).toEqual({
			status: "failed",
			message:
				"The text changed since the comment, so the file no longer holds its lines.",
		});
	});

	it("says a line breaks at a lone carriage return where one does", () => {
		expect(foundPinned(PIN, { status: "unnumbered" })).toMatchObject({
			status: "failed",
			message: expect.stringContaining(
				"A line of this file breaks at a lone carriage return",
			),
		});
	});

	it("says why Git refuses the file's lines", () => {
		const refused = { status: "refused", reason: "binary" } as const;

		expect(foundPinned(PIN, refused)).toEqual(refused);
	});
});
