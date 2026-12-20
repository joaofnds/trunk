import { describe, expect, it } from "vitest";
import { threadHistoryTarget } from "./thread-history.js";
import type { Anchor } from "./types.js";

const COMMIT = "c0ffee0000000000000000000000000000000000";
const PARENT = "decade0000000000000000000000000000000000";

const ANCHOR: Anchor = {
	commit_oid: COMMIT,
	file_path: "src/backoff.ts",
	source: "Diff",
	side: "New",
	start_line: 4,
	end_line: 6,
};

describe("threadHistoryTarget", () => {
	it("presses the lines a comment on a commit's change names on that commit", () => {
		const target = threadHistoryTarget(
			{ anchor: ANCHOR, wholeFile: false },
			PARENT,
		);

		expect(target).toEqual({
			kind: "lines",
			shown: {
				side: { type: "commit", oid: COMMIT },
				path: "src/backoff.ts",
				lines: { first: 4, last: 6 },
				shownId: null,
				ignoreWhitespace: false,
			},
		});
	});

	it("presses the file a comment on a whole file names", () => {
		const target = threadHistoryTarget(
			{ anchor: ANCHOR, wholeFile: true },
			PARENT,
		);

		expect(target).toEqual({
			kind: "file",
			shown: { side: { type: "commit", oid: COMMIT }, path: "src/backoff.ts" },
		});
	});

	it("presses lines a commit took out on its parent, at the path the anchor names", () => {
		const target = threadHistoryTarget(
			{ anchor: { ...ANCHOR, side: "Old" }, wholeFile: false },
			PARENT,
		);

		expect(target).toEqual({
			kind: "lines",
			shown: {
				side: { type: "commit", oid: PARENT },
				path: "src/backoff.ts",
				lines: { first: 4, last: 6 },
				shownId: null,
				ignoreWhitespace: false,
			},
		});
	});

	it("presses nothing before a commit with no parent", () => {
		const target = threadHistoryTarget(
			{ anchor: { ...ANCHOR, side: "Old" }, wholeFile: false },
			null,
		);

		expect(target).toBeNull();
	});
});
