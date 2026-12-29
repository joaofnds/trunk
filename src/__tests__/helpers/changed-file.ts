import type {
	Change,
	DiffHunk,
	DiffLine,
	DiffOrigin,
	FileDiff,
} from "../../lib/command-replies.js";
import { hunkOf } from "./hunk-of.js";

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

export function changedFile(hunks: readonly DiffHunk[], path = PATH): FileDiff {
	return {
		path,
		old_path: null,
		status: "Modified",
		untracked: false,
		is_binary: false,
		old_mode: "Plain",
		new_mode: "Plain",
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hidden_whitespace_changes: 0,
		hunks,
	};
}

export function hunkOfLines(lines: readonly DiffLine[]): DiffHunk {
	return hunkWith(`@@ -1,${lines.length} +1,${lines.length} @@`, lines);
}

export function fileOfLines(
	lines: readonly DiffLine[],
	{ path, status = "Modified" }: { path: string; status?: Change | null },
): FileDiff {
	return { ...changedFile([hunkOfLines(lines)], path), status };
}

export function oneAddedLine(content: string, spans: DiffLine["spans"] = []) {
	return changedFile([
		hunkWith("@@ -1,0 +1,1 @@", [{ ...added(content, 1), spans }]),
	]);
}
