import { describe, expect, it } from "vitest";
import {
	added,
	noNewlineMarker,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { codeLine, gripLabel, takesNewComment } from "./diff-line.js";

describe("gripLabel", () => {
	it.each([
		{
			name: "an added line by its new number",
			given: added("a", 12),
			label: "Select added line 12",
		},
		{
			name: "a removed line by its old number",
			given: removed("a", 7),
			label: "Select removed line 7",
		},
		{
			name: "an unchanged line by its new number",
			given: unchanged("a", 44, 45),
			label: "Select line 45",
		},
	])("names $name", ({ given, label }) => {
		expect(gripLabel(given)).toBe(label);
	});
});

describe("takesNewComment", () => {
	it.each([
		{ kind: "commit", given: added("a", 12), takes: true },
		{ kind: "commit", given: removed("a", 7), takes: true },
		{ kind: "commit", given: unchanged("a", 44, 45), takes: true },
		{ kind: "unstaged", given: unchanged("a", 44, 45), takes: true },
		{ kind: "unstaged", given: added("a", 12), takes: true },
		{ kind: "unstaged", given: removed("a", 7), takes: false },
		{ kind: "staged", given: removed("a", 7), takes: true },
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
		expect(codeLine(unchanged(content, 1))).toBe("let a = 1;");
	});
});
