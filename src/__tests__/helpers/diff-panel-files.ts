import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";

export const testDiff: FileDiff = {
	path: "src/main.ts",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -1,3 +1,4 @@",
			fingerprint: "main",
			old_start: 1,
			old_lines: 3,
			new_start: 1,
			new_lines: 4,
			lines: [
				{
					origin: "Context",
					content: "import { foo } from 'bar';",
					old_lineno: 1,
					new_lineno: 1,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Delete",
					content: "const x = 1;",
					old_lineno: 2,
					new_lineno: null,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "const x = 2;",
					old_lineno: null,
					new_lineno: 2,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "const y = 3;",
					old_lineno: null,
					new_lineno: 3,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Context",
					content: "export { x };",
					old_lineno: 3,
					new_lineno: 4,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

export function shiftDiffLines(file: FileDiff, offset: number): FileDiff {
	return {
		...file,
		hunks: file.hunks.map((hunk) => ({
			...hunk,
			old_start: hunk.old_start + offset,
			new_start: hunk.new_start + offset,
			lines: hunk.lines.map((line) => ({
				...line,
				old_lineno: line.old_lineno === null ? null : line.old_lineno + offset,
				new_lineno: line.new_lineno === null ? null : line.new_lineno + offset,
			})),
		})),
	};
}

export const nonMergeCommit: CommitDetail = {
	oid: "abc123def456",
	short_oid: "abc123d",
	summary: "a normal commit",
	body: null,
	message: "a normal commit",
	author_name: "A",
	author_email: "a@example.com",
	author_timestamp: 0,
	committer_name: "A",
	committer_email: "a@example.com",
	committer_timestamp: 0,
	parent_oids: ["parent1"],
	is_stash: false,
};

export const mergeCommit: CommitDetail = {
	...nonMergeCommit,
	oid: "merge999",
	short_oid: "merge99",
	parent_oids: ["parent1", "parent2"],
};

// Each hunk has a fixed-height header, then one 18px row per line.
export const navDiff: FileDiff = {
	path: "src/main.ts",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -1,2 +1,2 @@",
			old_start: 1,
			old_lines: 2,
			new_start: 1,
			new_lines: 2,
			lines: [
				{
					origin: "Context",
					content: "alpha",
					old_lineno: 1,
					new_lineno: 1,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Context",
					content: "beta",
					old_lineno: 2,
					new_lineno: 2,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
		{
			// The old side declares one more line than the hunk carries, which
			// is the shape a jump to an unrepresented line number takes.
			header: "@@ -10,3 +10,2 @@",
			old_start: 10,
			old_lines: 3,
			new_start: 10,
			new_lines: 2,
			lines: [
				{
					origin: "Context",
					content: "gamma",
					old_lineno: 10,
					new_lineno: 10,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Delete",
					content: "delta",
					old_lineno: 11,
					new_lineno: null,
					spans: [],
					pairing: { kind: "unknown" },
				},
				{
					origin: "Add",
					content: "epsilon",
					old_lineno: null,
					new_lineno: 11,
					spans: [],
					pairing: { kind: "unknown" },
				},
			],
		},
	],
};

export const secondHunkTop = FIXED_ROW_HEIGHTS.hunkHeader + 2 * 18;
