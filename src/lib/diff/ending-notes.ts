import type { DiffLine } from "../command-replies.js";
import { pairLines } from "../files/line-pairs.js";
import { isChange } from "./diff-line.js";

type LineEnding = "LF" | "CRLF";

/** What the end of a line says of its line break, by the line's index in its
 *  hunk. */
type EndingNotes = Map<number, string>;

export function endingNotes(
	lines: readonly DiffLine[],
	{ invisibles }: { readonly invisibles: boolean },
): ReadonlyMap<number, string> {
	const notes: EndingNotes = new Map();
	const changedTo = new Set<LineEnding | null>();
	for (const [index, line] of lines.entries()) {
		if (line.origin === "NoNewline") {
			notes.set(index - 1, "No newline at end of file");
			continue;
		}

		const ending = endingOf(line);
		if (isChange(line)) changedTo.add(ending);
		if (invisibles && ending === "CRLF") notes.set(index, ending);
	}

	if (changedTo.has("LF") && changedTo.has("CRLF")) {
		noteChangedEndings(lines, notes);
	}

	return notes;
}

function noteChangedEndings(
	lines: readonly DiffLine[],
	notes: EndingNotes,
): void {
	for (const { left, right } of pairLines(lines)) {
		if (!left || !right) continue;

		const before = endingOf(left.line);
		const after = endingOf(right.line);
		if (before === null || after === null || before === after) continue;

		notes.set(left.lineIndex, before);
		notes.set(right.lineIndex, after);
	}
}

function endingOf({ content }: DiffLine): LineEnding | null {
	if (content.endsWith("\r\n")) return "CRLF";

	return content.endsWith("\n") ? "LF" : null;
}
