import type {
	DiffHunk,
	DiffLine,
	DiffOrigin,
	FileDiff,
	Side,
	Thread,
} from "../../lib/command-replies.js";
import type { BuildOptions } from "../../lib/diff/build-diff-rows.js";
import type { DiffRow, DiffRowModel } from "../../lib/diff/diff-rows.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { hunkOf } from "./hunk-of.js";
import { aThread } from "./thread-fixture.js";

export const PATH = "src/main.ts";

export function added(content: string, newLine: number): DiffLine {
	return lineAt("Add", content, { oldLine: null, newLine });
}

export function removed(content: string, oldLine: number): DiffLine {
	return lineAt("Delete", content, { oldLine, newLine: null });
}

export function unchanged(
	content: string,
	oldLine: number,
	newLine = oldLine,
): DiffLine {
	return lineAt("Context", content, { oldLine, newLine });
}

function lineAt(
	origin: DiffOrigin,
	content: string,
	{ oldLine, newLine }: { oldLine: number | null; newLine: number | null },
): DiffLine {
	return {
		origin,
		content,
		old_lineno: oldLine,
		new_lineno: newLine,
		spans: [],
		pairing: { kind: "unknown" },
	};
}

export function hunkWith(header: string, lines: DiffLine[]): DiffHunk {
	return { ...hunkOf(header), lines };
}

/** The diff of the file at `path`, which is `PATH` unless a test compares two. */
export function changedFile(hunks: DiffHunk[], path = PATH): FileDiff {
	return {
		path,
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks,
	};
}

export function binaryFile(): FileDiff {
	return {
		...changedFile([], "assets/logo.png"),
		is_binary: true,
		old_size: 6,
		new_size: 8,
	};
}

/** Two hunks: an unchanged line and an added one, then an unchanged line. */
export const twoHunks = changedFile([
	hunkWith("@@ -1 +1,2 @@", [unchanged("first", 1), added("second", 2)]),
	hunkWith("@@ -9 +9 @@", [unchanged("third", 9)]),
]);

/** One context line, two removed and one added. Side by side the context is on
 *  both halves, the first removal faces the addition, and the second faces
 *  nothing. */
export const pairable = changedFile([
	hunkWith("@@ -1,3 +1,2 @@", [
		unchanged("first", 1),
		removed("old a", 2),
		removed("old b", 3),
		added("new a", 2),
	]),
]);

export const otherFile = changedFile(
	[hunkWith("@@ -1 +1 @@", [unchanged("only", 1)])],
	"src/other.ts",
);

/** A thread on lines `start` to `end` of the file at `PATH`. */
export function threadOn(
	id: string,
	side: Side,
	start: number,
	end = start,
): Thread {
	return aThread({
		id,
		review_id: "review-1",
		text: id,
		anchor: {
			commit_oid: "oid",
			file_path: PATH,
			source: "FullFile",
			side,
			start_line: start,
			end_line: end,
		},
	});
}

/** The file shown whole with every thread on show, save what a test names. */
export function rowOptions(
	overrides: Partial<BuildOptions> = {},
): BuildOptions {
	return {
		content: "full",
		comments: [],
		reviewFilter: ALL_THREADS,
		collapsed: new Set(),
		fileHeaders: false,
		tabSize: 4,
		invisibles: false,
		composer: null,
		...overrides,
	};
}

/** The rows in order: a comment as the ids of its threads, any other by its
 *  kind. */
export function shapesOf({ rows }: DiffRowModel): (string | string[])[] {
	return rows.map((row) =>
		row.kind === "comment" ? row.threads.map(({ id }) => id) : row.kind,
	);
}

/** The rows of one kind, in order. */
export function rowsOf<Kind extends DiffRow["kind"]>(
	{ rows }: DiffRowModel,
	kind: Kind,
): Extract<DiffRow, { kind: Kind }>[] {
	return rows.filter(
		(row): row is Extract<DiffRow, { kind: Kind }> => row.kind === kind,
	);
}
