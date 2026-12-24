import type {
	DiffHunk,
	DiffLine,
	DiffOrigin,
	DiffStatus,
	FileDiff,
} from "../../lib/command-replies.js";
import { hunkOf } from "./hunk-of.js";

/** The file a changed file is, where a test names no other. */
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

/** git's "\ No newline at end of file", as libgit2 hands it back: a line of the
 *  hunk, with the newline that closes the annotated line still attached. */
export function noNewlineMarker(): DiffLine {
	return lineAt("NoNewline", "\n\\ No newline at end of file\n", {
		oldLine: null,
		newLine: null,
	});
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

export function hunkWith(header: string, lines: readonly DiffLine[]): DiffHunk {
	return { ...hunkOf(header), lines };
}

/** The diff of the file at `path`, which is `PATH` unless a test compares two. */
export function changedFile(hunks: readonly DiffHunk[], path = PATH): FileDiff {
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

/** A hunk of `lines`, for a test that reads neither its header nor the spans
 *  the header gives. */
export function hunkOfLines(lines: readonly DiffLine[]): DiffHunk {
	return hunkWith(`@@ -1,${lines.length} +1,${lines.length} @@`, lines);
}

/** The diff of a file whose one hunk is `lines`. */
export function fileOfLines(
	lines: readonly DiffLine[],
	{ path, status = "Modified" }: { path: string; status?: DiffStatus },
): FileDiff {
	return { ...changedFile([hunkOfLines(lines)], path), status };
}

/** A file a commit changed, as a commit's file list holds it, with no content
 *  read, so a test names only its path and what the commit did to it. */
export function aChangedFile(
	path: string,
	status: DiffStatus = "Modified",
): FileDiff {
	return { ...changedFile([], path), status };
}
