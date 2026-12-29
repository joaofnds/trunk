import { describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import type { ReviewSnapshots } from "../command-replies.js";
import { buildTree } from "../files/build-tree.js";
import { type FileKey, pathKey } from "../files/file-status.js";
import {
	buildCommentTallies,
	commitOidOf,
	fileTalliesForOid,
	fileTallyKey,
	tallyInSubtree,
} from "./comment-tallies.js";
import { ALL_THREADS, type ReviewTally } from "./review-filter.js";
import { NO_SNAPSHOTS } from "./review-store-read.js";

describe(commitOidOf, () => {
	it("returns the anchor's commit oid for a line comment", () => {
		expect(
			commitOidOf(
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
			),
		).toBe("abc");
	});

	it("returns the top-level commit oid for a note", () => {
		expect(commitOidOf(new ThreadBuilder({ commit_oid: "def" }).build())).toBe(
			"def",
		);
	});

	it("returns null for a note with no commit oid", () => {
		expect(commitOidOf(new ThreadBuilder().build())).toBeNull();
	});
});

describe(buildCommentTallies, () => {
	it("counts nothing without comments", () => {
		const tallies = buildCommentTallies([], NO_SNAPSHOTS, ALL_THREADS);

		expect(tallies).toEqual({
			byCommit: new Map(),
			uncommitted: {},
			byFile: new Map(),
			byCurrentFile: new Map(),
		});
	});

	it("counts nothing while every thread is hidden", () => {
		const tallies = buildCommentTallies(
			[
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
				new ThreadBuilder({ commit_oid: "abc" }).build(),
			],
			NO_SNAPSHOTS,
			"none",
		);

		expect([tallies.byCommit.size, tallies.byFile.size]).toEqual([0, 0]);
	});

	it("counts a line comment under its commit and its file", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
			],
			NO_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 1 });
		expect(
			byFile.get(fileTallyKey({ commitOid: "abc", filePath: "a.ts" })),
		).toEqual({ open: 1 });
	});

	it("counts a note under its commit and no file", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[new ThreadBuilder({ commit_oid: "abc" }).build()],
			NO_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 1 });
		expect(byFile.size).toBe(0);
	});

	it("counts a commit's files and its notes together", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
				new ThreadBuilder({ commit_oid: "abc" }).build(),
			],
			NO_SNAPSHOTS,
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
				new ThreadBuilder({ state: "addressed" })
					.onLines({ commit_oid: "abc", file_path: "mixed.ts" })
					.build(),
				new ThreadBuilder({ state: "open" })
					.onLines({ commit_oid: "abc", file_path: "mixed.ts" })
					.build(),
				new ThreadBuilder({ state: "addressed" })
					.onLines({ commit_oid: "abc", file_path: "addressed.ts" })
					.build(),
			],
			NO_SNAPSHOTS,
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
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
				new ThreadBuilder({ state: "done" })
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
			],
			NO_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(byCommit.get("abc")).toEqual({ open: 1 });
	});

	it("counts the states a filter shows, resolved ones too", () => {
		const { byCommit, byFile } = buildCommentTallies(
			[
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
				new ThreadBuilder({ state: "done" })
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
			],
			NO_SNAPSHOTS,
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
			const { byCommit, uncommitted } = buildCommentTallies(
				[
					new ThreadBuilder()
						.onLines({ commit_oid: "wt", file_path: "a.ts" })
						.build(),
					new ThreadBuilder({ state: "addressed" })
						.onLines({ commit_oid: "idx", file_path: "b.ts" })
						.build(),
					new ThreadBuilder()
						.onLines({ commit_oid: "abc", file_path: "c.ts" })
						.build(),
				],
				snapshots,
				ALL_THREADS,
			);

			expect(byCommit).toEqual(
				new Map([
					["wt", { open: 1 }],
					["idx", { addressed: 1 }],
					["abc", { open: 1 }],
				]),
			);
			expect(uncommitted).toEqual({ open: 1, addressed: 1 });
		});

		it("counts none there when every comment is on a commit", () => {
			const { uncommitted } = buildCommentTallies(
				[
					new ThreadBuilder()
						.onLines({ commit_oid: "abc", file_path: "a.ts" })
						.build(),
				],
				snapshots,
				ALL_THREADS,
			);

			expect(uncommitted).toEqual({});
		});
	});

	describe("when a thread is pinned to a file's own content", () => {
		it("counts it under the file, each state apart", () => {
			const { byCurrentFile } = buildCommentTallies(
				[
					new ThreadBuilder({ state: "open" })
						.pinnedTo({ file_path: "src/mixed.ts" })
						.build(),
					new ThreadBuilder({ state: "addressed" })
						.pinnedTo({ file_path: "src/mixed.ts" })
						.build(),
					new ThreadBuilder({ state: "addressed" })
						.pinnedTo({ file_path: "src/addressed.ts" })
						.build(),
				],
				NO_SNAPSHOTS,
				ALL_THREADS,
			);

			expect(byCurrentFile).toEqual(
				new Map([
					[pathKey("src/mixed.ts"), { open: 1, addressed: 1 }],
					[pathKey("src/addressed.ts"), { addressed: 1 }],
				]),
			);
		});

		it("leaves out a file whose threads are all resolved", () => {
			const { byCurrentFile } = buildCommentTallies(
				[
					new ThreadBuilder({ state: "done" })
						.pinnedTo({ file_path: "a.ts" })
						.build(),
				],
				NO_SNAPSHOTS,
				ALL_THREADS,
			);

			expect(byCurrentFile.has(pathKey("a.ts"))).toBe(false);
		});

		it("counts no comment left on a commit", () => {
			const { byCurrentFile } = buildCommentTallies(
				[
					new ThreadBuilder()
						.onLines({ commit_oid: "abc", file_path: "src/a.ts" })
						.build(),
					new ThreadBuilder({ commit_oid: "abc" }).build(),
				],
				NO_SNAPSHOTS,
				ALL_THREADS,
			);

			expect(byCurrentFile.size).toBe(0);
		});
	});
});

describe(fileTalliesForOid, () => {
	it("is empty without a commit", () => {
		const { byFile } = buildCommentTallies(
			[
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
			],
			NO_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(fileTalliesForOid(byFile, null).size).toBe(0);
	});

	it("holds the files of one commit by path", () => {
		const { byFile } = buildCommentTallies(
			[
				new ThreadBuilder()
					.onLines({ commit_oid: "abc", file_path: "a.ts" })
					.build(),
				new ThreadBuilder({ state: "addressed" })
					.onLines({ commit_oid: "abc", file_path: "dir/b.ts" })
					.build(),
				new ThreadBuilder()
					.onLines({ commit_oid: "xyz", file_path: "a.ts" })
					.build(),
			],
			NO_SNAPSHOTS,
			ALL_THREADS,
		);

		expect(fileTalliesForOid(byFile, "abc")).toEqual(
			new Map([
				[pathKey("a.ts"), { open: 1 }],
				[pathKey("dir/b.ts"), { addressed: 1 }],
			]),
		);
	});
});

describe(tallyInSubtree, () => {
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
		const tallies = new Map<FileKey, ReviewTally>([
			[pathKey("src/lib/a.ts"), { open: 2 }],
			[pathKey("src/components/b.ts"), { open: 1, addressed: 2 }],
			[pathKey("README.md"), { addressed: 1 }],
		]);

		expect(tallyInSubtree(tree, tallies)).toEqual({ open: 3, addressed: 3 });
	});

	it("reads a file under directories drawn as one row", () => {
		const tree = buildTree([makeFile("src/lib/utils/helper.ts")]);
		const tallies = new Map([
			[pathKey("src/lib/utils/helper.ts"), { open: 4 }],
		]);

		expect(tallyInSubtree(tree, tallies)).toEqual({ open: 4 });
	});
});
