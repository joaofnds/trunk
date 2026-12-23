import type { DiffLine, Side } from "../command-replies.js";
import type { PanelDiffKind } from "../review/comment-matching.js";

/** What a screen reader calls the control in a selectable line's gutter. The
 *  numbers it shows cannot name it: a hunk shows the same number on a removed
 *  line and on the added line that replaced it. */
export function gripLabel(line: DiffLine): string {
	if (line.origin === "Add") return `Select added line ${line.new_lineno}`;
	if (line.origin === "Delete") return `Select removed line ${line.old_lineno}`;
	return `Select line ${line.new_lineno}`;
}

export function isChange(line: DiffLine): boolean {
	return line.origin === "Add" || line.origin === "Delete";
}

/** Git's newline marker has no line number. An unstaged deletion has no
 * remaining line in the working tree for a new comment to anchor to. */
export function takesNewComment(
	diffKind: PanelDiffKind,
	line: DiffLine,
): boolean {
	if (line.origin === "NoNewline") return false;
	return !(diffKind === "unstaged" && line.origin === "Delete");
}

/** The side of the split layout a line's grip and comment control sit on. An
 *  unchanged line draws on both sides and takes them on the new one. */
export function splitSide(line: DiffLine): Side {
	return line.origin === "Delete" ? "Old" : "New";
}

/** The text a diff line shows as code, without the break that ends it. */
export function codeLine(line: DiffLine): string {
	return line.content.replace(/\r?\n$/, "");
}
