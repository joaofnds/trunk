import { describe, expect, it } from "vitest";
import type { DiffLine } from "../command-replies.js";
import { codeLine, gripLabel, takesNewComment } from "./diff-line.js";

function line(
	origin: DiffLine["origin"],
	content: string,
	oldLineno: number | null,
	newLineno: number | null,
): DiffLine {
	return {
		origin,
		content,
		old_lineno: oldLineno,
		new_lineno: newLineno,
		spans: [],
		pairing: { kind: "unknown" },
	};
}

/** git's "\ No newline at end of file", as libgit2 hands it back: a line of the
 *  hunk, with the newline that closes the annotated line still attached. */
function noNewlineMarker(): DiffLine {
	return line("NoNewline", "\n\\ No newline at end of file\n", null, null);
}

describe("gripLabel", () => {
	it.each([
		{
			name: "an added line by its new number",
			given: line("Add", "a", null, 12),
			label: "Select added line 12",
		},
		{
			name: "a removed line by its old number",
			given: line("Delete", "a", 7, null),
			label: "Select removed line 7",
		},
		{
			name: "an unchanged line by its new number",
			given: line("Context", "a", 44, 45),
			label: "Select line 45",
		},
	])("names $name", ({ given, label }) => {
		expect(gripLabel(given)).toBe(label);
	});
});

describe("takesNewComment", () => {
	it.each([
		{ kind: "commit", given: line("Add", "a", null, 12), takes: true },
		{ kind: "commit", given: line("Delete", "a", 7, null), takes: true },
		{ kind: "commit", given: line("Context", "a", 44, 45), takes: true },
		{ kind: "unstaged", given: line("Context", "a", 44, 45), takes: true },
		{ kind: "unstaged", given: line("Add", "a", null, 12), takes: true },
		{ kind: "unstaged", given: line("Delete", "a", 7, null), takes: false },
		{ kind: "staged", given: line("Delete", "a", 7, null), takes: true },
		{ kind: "commit", given: noNewlineMarker(), takes: false },
	] as const)(
		"on a $given.origin line of a $kind diff is $takes",
		({ kind, given, takes }) => {
			expect(takesNewComment(kind, given)).toBe(takes);
		},
	);
});

describe(codeLine, () => {
	it.each([
		{ ending: "LF", content: "let a = 1;\n" },
		{ ending: "CRLF", content: "let a = 1;\r\n" },
		{ ending: "none", content: "let a = 1;" },
	])("leaves out the line's break ($ending)", ({ content }) => {
		expect(codeLine(line("Context", content, 1, 1))).toBe("let a = 1;");
	});
});
