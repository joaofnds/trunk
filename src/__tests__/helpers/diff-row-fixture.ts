import type { FileDiff, Side, Thread } from "../../lib/command-replies.js";
import type { BuildOptions } from "../../lib/diff/build-diff-rows.js";
import type { DiffRow, DiffRowModel } from "../../lib/diff/diff-rows.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import {
	added,
	changedFile,
	hunkWith,
	PATH,
	removed,
	unchanged,
} from "./changed-file.js";
import { aReviewId, aThreadId } from "./review-ids.js";
import { ThreadBuilder } from "./thread-builder.js";

export function binaryFile(): FileDiff {
	return {
		...changedFile([], "assets/logo.png"),
		is_binary: true,
		old_size: 6,
		new_size: 8,
	};
}

export const twoHunks = changedFile([
	hunkWith("@@ -1 +1,2 @@", [unchanged("first", 1), added("second", 2)]),
	hunkWith("@@ -9 +9 @@", [unchanged("third", 9)]),
]);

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

export function threadOn(
	id: string,
	side: Side,
	start: number,
	end = start,
): Thread {
	return new ThreadBuilder({
		id: aThreadId(id),
		review_id: aReviewId("review-1"),
		text: id,
	})
		.onLines({
			commit_oid: "oid",
			file_path: PATH,
			source: "FullFile",
			side,
			start_line: start,
			end_line: end,
		})
		.build();
}

export function rowOptions(
	overrides: Partial<BuildOptions> = {},
): BuildOptions {
	return {
		content: "full",
		comments: [],
		reviewFilter: ALL_THREADS,
		tabSize: 4,
		invisibles: false,
		composer: null,
		...overrides,
	};
}

export function shapesOf({ rows }: DiffRowModel): (string | string[])[] {
	return rows.map((row) =>
		row.kind === "comment" ? row.threads.map(({ id }) => id) : row.kind,
	);
}

export function rowsOf<Kind extends DiffRow["kind"]>(
	{ rows }: DiffRowModel,
	kind: Kind,
): Extract<DiffRow, { kind: Kind }>[] {
	return rows.filter(
		(row): row is Extract<DiffRow, { kind: Kind }> => row.kind === kind,
	);
}
