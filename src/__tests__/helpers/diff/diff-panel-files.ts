import type { CommitDetail, FileDiff } from "../../../lib/command-replies.js";
import { FIXED_ROW_HEIGHTS } from "../../../lib/diff/diff-row-heights.js";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../changed-file.js";

export const testDiff: FileDiff = changedFile([
	{
		...hunkWith("@@ -1,3 +1,4 @@", [
			unchanged("import { foo } from 'bar';", 1),
			removed("const x = 1;", 2),
			added("const x = 2;", 2),
			added("const y = 3;", 3),
			unchanged("export { x };", 3, 4),
		]),
		fingerprint: "main",
	},
]);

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
export const navDiff: FileDiff = changedFile([
	hunkWith("@@ -1,2 +1,2 @@", [unchanged("alpha", 1), unchanged("beta", 2)]),
	// The old side declares one more line than the hunk carries, which
	// is the shape a jump to an unrepresented line number takes.
	hunkWith("@@ -10,3 +10,2 @@", [
		unchanged("gamma", 10),
		removed("delta", 11),
		added("epsilon", 11),
	]),
]);

export const secondHunkTop = FIXED_ROW_HEIGHTS.hunkHeader + 2 * 18;
