import type { FileAtCommit } from "../../lib/file-history.js";
import type { LineAuthor } from "../../lib/line-author.js";
import type { DiffHunk } from "../../lib/types.js";
import { FakeFileHistories } from "./fake-file-histories.js";
import { FakeLineAuthors } from "./fake-line-authors.js";

/** The blame and the diffs of a history a test makes up, line by line. */
export class MadeUpHistory {
	readonly authors = new FakeLineAuthors();
	readonly histories = new FakeFileHistories();

	/** Blames `line` of the file as `commit` holds it on `change`, which made
	 *  `hunk` to the file it had before it, where it had one. */
	blames(
		commit: string,
		line: number,
		change: LineAuthor,
		hunk?: DiffHunk,
	): void {
		this.authors.seedAt({ type: "commit", oid: commit }, line, change);

		const before = change.before;
		if (hunk === undefined || before === null) return;

		this.histories.seedHunks(
			before.commit,
			{ commit: change.commit, path: change.sourcePath },
			[hunk],
		);
	}
}

/** The last change to a line: `commit` left it at `line` of `path`, changing it
 *  from the file as `before` held it, or adding the file where that is null. */
export function aChange(props: {
	commit: string;
	path: string;
	line: number;
	before: FileAtCommit | null;
	time?: number;
	boundary?: boolean;
}): LineAuthor {
	return {
		commit: props.commit,
		summary: `Change ${props.commit}`,
		name: "Ana Lima",
		time: props.time ?? 1_765_000_000,
		sourcePath: props.path,
		sourceLine: props.line,
		credit: "changed",
		boundary: props.boundary ?? false,
		before: props.before,
	};
}

interface Side {
	readonly start: number;
	readonly lines: readonly string[];
}

/** The hunk, read with no context lines, that takes the `older` lines to the
 *  `newer` ones, each side numbered from its `start` and each line ending in
 *  the break git's diff keeps. */
export function aHunkOf(older: Side, newer: Side): DiffHunk {
	const removed = older.lines.map((content, at) => ({
		origin: "Delete" as const,
		content: `${content}\n`,
		old_lineno: older.start + at,
		new_lineno: null,
		spans: [],
	}));
	const added = newer.lines.map((content, at) => ({
		origin: "Add" as const,
		content: `${content}\n`,
		old_lineno: null,
		new_lineno: newer.start + at,
		spans: [],
	}));

	return {
		header: `@@ -${older.start},${older.lines.length} +${newer.start},${newer.lines.length} @@`,
		old_start: older.start,
		old_lines: older.lines.length,
		new_start: newer.start,
		new_lines: newer.lines.length,
		lines: [...removed, ...added],
	};
}
