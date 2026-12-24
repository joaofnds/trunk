import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import type { Anchor, ReviewSnapshots, Thread } from "../command-replies.js";
import { buildTree } from "../files/build-tree.js";
import type { ReviewTally } from "../types.js";
import {
	buildCommentTallies,
	commitOidForComment,
	fileTalliesForOid,
	fileTallyKey,
	tallyInSubtree,
} from "./comment-tallies.js";
import { ALL_THREADS } from "./review-filter.js";

const EMPTY_SNAPSHOTS: ReviewSnapshots = {
	working_tree_snapshot: null,
	index_snapshot: null,
};

function anchor(commitOid: string, filePath: string): Anchor {
	return {
		commit_oid: commitOid,
		file_path: filePath,
		source: "Diff",
		side: "New",
		start_line: 1,
		end_line: 1,
	};
}

function lineComment(
	id: string,
	at: Anchor,
	state: Thread["state"] = "open",
): Thread {
	return aThread({
		id: aThreadId(id),
		text: `comment ${id}`,
		state,
		anchor: at,
	});
}

function commitNote(id: string, commitOid: string): Thread {
	return aThread({
		id: aThreadId(id),
		text: `note ${id}`,
		commit_oid: commitOid,
	});
}

function currentFileComment(
	id: string,
	filePath: string,
	state: Thread["state"] = "open",
): Thread {
	return aThread({
		id: aThreadId(id),
		text: `pin ${id}`,
		state,
		content_pin: {
			file_path: filePath,
			block: "code",
			ordinal: 0,
			start_line: 1,
			end_line: 1,
		},
	});
}

describe("commitOidForComment", () => {
	it("returns the anchor's commit oid for a line comment", () => {
		expect(commitOidForComment(lineComment("c1", anchor("abc", "a.ts")))).toBe(
			"abc",
		);
	});

	it("returns the top-level commit oid for a note", () => {
		expect(commitOidForComment(commitNote("n1", "def"))).toBe("def");
	});

	it("returns empty string for a note with no commit oid", () => {
		const note = aThread({ id: aThreadId("n2"), text: "orphan note" });
		expect(commitOidForComment(note)).toBe("");
	});
});

describe(buildCommentTallies, () => {
	it("counts nothing without comments", () => {
		const tallies = buildCommentTallies([], EMPTY_SNAPSHOTS, ALL_THREADS);

		expect(tallies).toEqual({
			byCommit: new Map(),
			byFile: new Map(),
			byCurrentFile: new Map(),
		});
	});

	it("counts nothing while every thread is hidden", () => {
		const tallies = buildCommentTallies(
			[lineComment("c1", anchor("abc", "a.ts")), commitNote("n1", "abc")],
			EMPTY_SNAPSHOTS,
			"none",
		);

		expect([tallies.byCommit.size, tallies.byFile.size]).toEqual([0, 0]);
	});

	it("counts a line comment under its commit and its file", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[lineComment("c1", anchor("abc", "a.ts"))],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 1 });
		expect(
			byFile.get(fileTallyKey({ commitOid: "abc", filePath: "a.ts" })),
		).toEqual({ open: 1 });
	});

	it("counts a note under its commit and no file", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[commitNote("n1", "abc")],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 1 });
		expect(byFile.size).toBe(0);
	});

	it("counts a commit's files and its notes together", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[
				lineComment("c1", anchor("abc", "a.ts")),
				lineComment("c2", anchor("abc", "a.ts")),
				commitNote("n1", "abc"),
			],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 3 });
		expect(
			byFile.get(fileTallyKey({ commitOid: "abc", filePath: "a.ts" })),
		).toEqual({ open: 2 });
	});

	it("counts each state apart", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[
				lineComment("c1", anchor("abc", "mixed.ts"), "addressed"),
				lineComment("c2", anchor("abc", "mixed.ts"), "open"),
				lineComment("c3", anchor("abc", "addressed.ts"), "addressed"),
			],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit).toEqual(new Map([["abc", { open: 1, addressed: 2 }]]));
		expect(byFile).toEqual(
			new Map([
				["abc\0mixed.ts", { open: 1, addressed: 1 }],
				["abc\0addressed.ts", { addressed: 1 }],
			]),
		);
	});

	it("leaves resolved threads out while every thread shows", () => {
		const { byCommit } = buildCommentTallies(
			[
				lineComment("c1", anchor("abc", "a.ts")),
				lineComment("c2", anchor("abc", "a.ts"), "done"),
			],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 1 });
	});

	it("counts the states a filter shows, resolved ones too", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[
				lineComment("c1", anchor("abc", "a.ts")),
				lineComment("c2", anchor("abc", "a.ts"), "done"),
			],
			EMPTY_SNAPSHOTS,
			{ states: ["done"], stale: true },
		);

		expect(byCommit.get("abc")).toEqual({ done: 1 });
		expect(
			byFile.get(fileTallyKey({ commitOid: "abc", filePath: "a.ts" })),
		).toEqual({ done: 1 });
	});

	describe("when comments sit on uncommitted work", () => {
		const snapshots: ReviewSnapshots = {
			working_tree_snapshot: "wt",
			index_snapshot: "idx",
		};

		it("counts those of the working tree and the index in one row", () => {
			const { byCommit } = buildCommentTallies(
				[
					lineComment("c1", anchor("wt", "a.ts")),
					lineComment("c2", anchor("idx", "b.ts"), "addressed"),
					lineComment("c3", anchor("abc", "c.ts")),
				],
				snapshots,
				ALL_THREADS,
			);

			expect(byCommit).toEqual(
				new Map([
					["wt", { open: 1 }],
					["idx", { addressed: 1 }],
					["abc", { open: 1 }],
					["__wip__", { open: 1, addressed: 1 }],
				]),
			);
		});

		it("leaves that row out when every comment is on a commit", () => {
			const { byCommit } = buildCommentTallies(
				[lineComment("c1", anchor("abc", "a.ts"))],
				snapshots,
				ALL_THREADS,
			);

			expect(byCommit.has("__wip__")).toBe(false);
		});
	});

	describe("when a thread is pinned to a file's own content", () => {
		it("counts it under the file, each state apart", () => {
			const { byCurrentFile } = buildCommentTallies(
				[
					currentFileComment("a", "src/mixed.ts", "open"),
					currentFileComment("b", "src/mixed.ts", "addressed"),
					currentFileComment("c", "src/addressed.ts", "addressed"),
				],
				EMPTY_SNAPSHOTS,
				ALL_THREADS,
			);

			expect(byCurrentFile).toEqual(
				new Map([
					["src/mixed.ts", { open: 1, addressed: 1 }],
					["src/addressed.ts", { addressed: 1 }],
				]),
			);
		});

		it("leaves out a file whose threads are all resolved", () => {
			const { byCurrentFile } = buildCommentTallies(
				[currentFileComment("done", "a.ts", "done")],
				EMPTY_SNAPSHOTS,
				ALL_THREADS,
			);

			expect(byCurrentFile.has("a.ts")).toBe(false);
		});

		it("counts no comment left on a commit", () => {
			const { byCurrentFile } = buildCommentTallies(
				[lineComment("x", anchor("abc", "src/a.ts")), commitNote("y", "abc")],
				EMPTY_SNAPSHOTS,
				ALL_THREADS,
			);

			expect(byCurrentFile.size).toBe(0);
		});
	});
});

describe(fileTalliesForOid, () => {
	it("is empty without a commit", () => {
		const { byFile } = buildCommentTallies(
			[lineComment("c1", anchor("abc", "a.ts"))],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(fileTalliesForOid(byFile, null).size).toBe(0);
	});

	it("holds the files of one commit by path", () => {
		const { byFile } = buildCommentTallies(
			[
				lineComment("c1", anchor("abc", "a.ts")),
				lineComment("c2", anchor("abc", "dir/b.ts"), "addressed"),
				lineComment("c3", anchor("xyz", "a.ts")),
			],
			EMPTY_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(fileTalliesForOid(byFile, "abc")).toEqual(
			new Map([
				["a.ts", { open: 1 }],
				["dir/b.ts", { addressed: 1 }],
			]),
		);
	});
});

describe("tallyInSubtree", () => {
	it("counts nothing when no descendant has a comment", () => {
		const tree = buildTree([makeFile("src/a.ts"), makeFile("src/b.ts")]);

		expect(tallyInSubtree(tree, new Map())).toEqual({});
	});

	it("sums the files of nested directories by state", () => {
		const tree = buildTree([
			makeFile("src/lib/a.ts"),
			makeFile("src/components/b.ts"),
			makeFile("README.md"),
		]);
		const tallies = new Map<string, ReviewTally>([
			["src/lib/a.ts", { open: 2 }],
			["src/components/b.ts", { open: 1, addressed: 2 }],
			["README.md", { addressed: 1 }],
		]);

		expect(tallyInSubtree(tree, tallies)).toEqual({ open: 3, addressed: 3 });
	});

	it("reads a file under directories drawn as one row", () => {
		const tree = buildTree([makeFile("src/lib/utils/helper.ts")]);
		const tallies = new Map([["src/lib/utils/helper.ts", { open: 4 }]]);

		expect(tallyInSubtree(tree, tallies)).toEqual({ open: 4 });
	});
});
