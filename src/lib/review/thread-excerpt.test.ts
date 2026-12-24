import { describe, expect, it } from "vitest";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import type { Anchor, MergedSpan } from "../command-replies.js";
import { threadExcerpt } from "./thread-excerpt.js";

function aDiffThread(
	excerpt: string,
	{
		spans = [],
		...anchor
	}: Partial<Anchor> & { spans?: readonly (readonly MergedSpan[])[] } = {},
) {
	return aThread({
		anchor: {
			commit_oid: "abc123",
			file_path: "src/foo.ts",
			source: "Diff",
			side: "New",
			start_line: 10,
			end_line: 11,
			...anchor,
		},
		cached_excerpt: excerpt,
		excerpt_spans: spans,
	});
}

function numbers(...props: Parameters<typeof aDiffThread>) {
	return threadExcerpt(aDiffThread(...props)).map((line) => line.number);
}

const GAP = "\u2026 3 lines unchanged \u2026";

describe("threadExcerpt", () => {
	it("holds no lines for a note on a whole commit", () => {
		expect(threadExcerpt(aThread({ cached_excerpt: "+a" }))).toEqual([]);
	});

	it("holds a current-file comment's lines as plain code", () => {
		const thread = aThread({
			cached_excerpt: "- item",
			content_pin: {
				file_path: "list.md",
				block: "- item",
				ordinal: 0,
				start_line: 4,
				end_line: 4,
			},
		});

		expect(threadExcerpt(thread)).toMatchObject([
			{ kind: "plain", content: "- item", number: 4 },
		]);
	});

	it("takes the diff prefix off the code", () => {
		const lines = threadExcerpt(aDiffThread("+new\n-old\n same"));

		expect(
			lines.map(({ kind, gutter, content }) => [kind, gutter, content]),
		).toEqual([
			["add", "+", "new"],
			["del", "-", "old"],
			["context", " ", "same"],
		]);
	});

	describe("numbering", () => {
		it("counts from the first line of the range", () => {
			expect(numbers("+a\n b")).toEqual([10, 11]);
		});

		it("leaves the other side's lines unnumbered", () => {
			expect(numbers("-a\n+b", { end_line: 10 })).toEqual([null, 10]);
		});

		it("counts back from the range's end when the other side comes first", () => {
			expect(numbers("-old\n b\n+new", { start_line: 3, end_line: 3 })).toEqual(
				[null, 2, 3],
			);
		});

		it("counts the old file's lines on the old side", () => {
			expect(
				numbers("-a\n+b\n c", { side: "Old", start_line: 10, end_line: 10 }),
			).toEqual([10, null, 11]);
		});

		it("counts the range between two lines of the other side it fills", () => {
			expect(numbers("-a\n+b\n+c\n-d")).toEqual([null, 10, 11, null]);
		});

		it("numbers nothing when the range cannot say where the lines start", () => {
			expect(numbers("-a\n b\n+c\n-d", { end_line: 10 })).toEqual([
				null,
				null,
				null,
				null,
			]);
		});

		it("counts past the lines a gap stands for", () => {
			expect(
				numbers(`a\n${GAP}\nb`, { source: "FullFile", end_line: 14 }),
			).toEqual([10, null, 14]);
		});
	});

	describe("dropping the shared indent", () => {
		it("starts at the least indented line", () => {
			const lines = threadExcerpt(
				aDiffThread("+\t\tif (x) {\n \t\t\treturn;\n \t\t}"),
			);

			expect(lines.map((line) => line.content)).toEqual([
				"if (x) {",
				"\treturn;",
				"}",
			]);
		});

		it("passes over blank lines and gaps", () => {
			const lines = threadExcerpt(
				aDiffThread(`  a\n\n${GAP}\n  b`, { source: "FullFile" }),
			);

			expect(lines.map((line) => line.content)).toEqual(["a", "", GAP, "b"]);
		});

		it("keeps each span on its own code", () => {
			const span = (start: number, end: number, syntax_class = "") => ({
				start,
				end,
				syntax_class,
				emphasized: false,
			});

			const [line] = threadExcerpt(
				aDiffThread("+  let x", {
					spans: [[span(0, 2), span(2, 5, "syn-keyword"), span(5, 7)]],
				}),
			);

			expect(line.spans).toEqual([span(0, 3, "syn-keyword"), span(3, 5)]);
		});
	});
});
