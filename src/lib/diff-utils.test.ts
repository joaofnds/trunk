import { describe, expect, it } from "vitest";
import type { DiffLine } from "./command-replies.js";
import {
	codeLine,
	gripLabel,
	pairLines,
	takesNewComment,
} from "./diff-utils.js";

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

describe("pairLines", () => {
	it("rejects an unknown line origin from the backend", () => {
		const lines = JSON.parse('[{"origin":"Addition","content":"new"}]');

		expect(() => pairLines(lines)).toThrow("Unknown diff origin Addition");
	});

	describe("when git's no-newline marker sits inside a run", () => {
		it("seats the replacement it splits in a single row", () => {
			const lines = [
				line("Delete", "last line", 4, null),
				noNewlineMarker(),
				line("Add", "last line\n", null, 4),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("last line");
			expect(rows[0].right?.line.content).toBe("last line\n");
		});

		it("keeps each side's lineIndex pointing at its own line", () => {
			const lines = [
				line("Delete", "last line", 4, null),
				noNewlineMarker(),
				line("Add", "last line\n", null, 4),
			];

			const rows = pairLines(lines);

			expect([rows[0].left?.lineIndex, rows[0].right?.lineIndex]).toEqual([
				0, 2,
			]);
		});

		it("gives the marker no row of its own", () => {
			const lines = [
				line("Context", "a\n", 1, 1),
				line("Delete", "last line", 2, null),
				noNewlineMarker(),
				line("Add", "last line\n", null, 2),
			];

			const rows = pairLines(lines);

			const rendered = rows.flatMap((row) =>
				[row.left?.line.content, row.right?.line.content].filter(
					(content) => content !== undefined,
				),
			);
			expect(rendered).not.toContain("\n\\ No newline at end of file\n");
		});
	});

	describe("when the marker closes a run", () => {
		it("occupies no row after a trailing add", () => {
			const lines = [
				line("Delete", "old\n", 1, null),
				line("Add", "new", null, 1),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("old\n");
			expect(rows[0].right?.line.content).toBe("new");
		});

		it("occupies no row after a trailing context line", () => {
			const lines = [
				line("Delete", "x\n", 1, null),
				line("Add", "CHANGED\n", null, 1),
				line("Context", "last", 2, 2),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(2);
			expect(rows[1].left?.line.content).toBe("last");
			expect(rows[1].right?.line.content).toBe("last");
		});
	});

	describe("when both sides lack the final newline", () => {
		it("seats the replacement in one row despite a marker on each side", () => {
			const lines = [
				line("Delete", "old last", 2, null),
				noNewlineMarker(),
				line("Add", "new last", null, 2),
				noNewlineMarker(),
			];

			const rows = pairLines(lines);

			expect(rows).toHaveLength(1);
			expect(rows[0].left?.line.content).toBe("old last");
			expect(rows[0].right?.line.content).toBe("new last");
		});
	});
});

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
