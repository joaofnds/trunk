import type { DiffLine, Side } from "../command-replies.js";

/** The numbers shown cannot name the control: a hunk shows the same number
 *  on a removed line and on the added line that replaced it. */
export function gripLabel(line: DiffLine): string {
	if (line.origin === "Add") return `Select added line ${line.new_lineno}`;

	if (line.origin === "Delete") return `Select removed line ${line.old_lineno}`;

	return `Select line ${line.new_lineno}`;
}

export function isChange(line: DiffLine): boolean {
	return line.origin === "Add" || line.origin === "Delete";
}

export function splitSide(line: DiffLine): Side {
	return line.origin === "Delete" ? "Old" : "New";
}

export function codeLine(line: DiffLine): string {
	return line.content.replace(/\r?\n$/, "");
}
