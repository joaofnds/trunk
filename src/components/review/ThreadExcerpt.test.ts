import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { pressText } from "../../__tests__/helpers/press-text.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import {
	anchor,
	comment,
	numberedLines,
	showExcerpt,
	showLongExcerpt,
} from "../../__tests__/helpers/review/shown-excerpt.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import {
	EXCERPT,
	EXCERPT_CODE,
	EXCERPT_NUMBER,
} from "../../__tests__/helpers/thread-parts.js";
import { copiedCode } from "../../lib/diff/code-copy.js";
import ThreadExcerpt from "./ThreadExcerpt.svelte";

describe(ThreadExcerpt, () => {
	it("numbers its lines beside the code", () => {
		const { container } = showExcerpt();

		expect(textsOf(container, EXCERPT_NUMBER)).toEqual(["10", "11"]);
	});

	it("draws nothing for a thread that saved no code", () => {
		const { container } = showExcerpt({
			thread: { ...comment, cached_excerpt: null },
		});

		expect(container.querySelector(EXCERPT)).toBeNull();
	});

	it("colours the excerpt's code by the spans the backend sends", () => {
		const { container } = showExcerpt({
			thread: {
				...comment,
				cached_excerpt: "+let x",
				excerpt_spans: [
					[
						{
							start: 0,
							end: 3,
							syntax_class: "syn-keyword",
							emphasized: false,
						},
						{ start: 3, end: 6, syntax_class: "", emphasized: false },
					],
				],
			},
		});

		expect(
			container.querySelector(`${EXCERPT} .syn-keyword`),
		).toHaveTextContent("let");
	});

	describe("copying an excerpt", () => {
		afterEach(() => {
			document.getSelection()?.removeAllRanges();
		});

		it("copies a full-file excerpt's lines without its unchanged-lines marker", () => {
			const { container } = showExcerpt({
				thread: {
					...comment,
					anchor: {
						...anchor,
						source: "FullFile",
						start_line: 10,
						end_line: 14,
					},
					cached_excerpt: "a\n\u2026 3 lines unchanged \u2026\nb",
				},
			});
			const lines = container.querySelectorAll(EXCERPT_CODE);
			const first = lines[0]?.firstChild;
			const last = lines[2]?.firstChild;
			const selection = document.getSelection();
			if (!first || !last || !selection) {
				throw new Error("No excerpt to select");
			}

			pressText(first);
			selection.setBaseAndExtent(first, 0, last, 1);

			expect(copiedCode(selection)).toBe("a\nb");
		});
	});

	describe("capping a long excerpt at 10 lines", () => {
		const long = numberedLines(25);

		beforeEach(() => void recordReveals());

		it("shows its first 10 lines and how many more it holds", () => {
			const { container } = showLongExcerpt(long);

			expect(textsOf(container, EXCERPT_CODE)).toEqual(long.slice(0, 10));
			expect(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			).toBeInTheDocument();
		});

		it("shows every line once asked", async () => {
			const { container } = showLongExcerpt(long);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			);

			expect(textsOf(container, EXCERPT_CODE)).toEqual(long);
		});

		it("folds back to its first 10 lines", async () => {
			const { container } = showLongExcerpt(long);
			await fireEvent.click(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show fewer lines" }),
			);

			expect(textsOf(container, EXCERPT_CODE)).toEqual(long.slice(0, 10));
		});

		it("brings its control back into view once folded, so the reader stays on the card", async () => {
			const { container } = showLongExcerpt(long);
			const rowsAtScroll: number[] = [];
			const revealed = recordReveals(() =>
				rowsAtScroll.push(textsOf(container, EXCERPT_CODE).length),
			);
			await fireEvent.click(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show fewer lines" }),
			);
			await tick();

			expect(revealed).toEqual([
				screen.getByRole("button", { name: "Show 15 more lines" }),
			]);
			expect(rowsAtScroll).toEqual([10]);
		});

		it("counts lines of code, not an unchanged-lines marker, toward its 10 and its rest", () => {
			const { container } = showExcerpt({
				thread: {
					...comment,
					anchor: {
						...anchor,
						source: "FullFile",
						start_line: 1,
						end_line: 320,
					},
					cached_excerpt: [
						...numberedLines(4),
						"\u2026 300 lines unchanged \u2026",
						...numberedLines(10),
					].join("\n"),
				},
			});

			expect(textsOf(container, EXCERPT_CODE)).toHaveLength(11);
			expect(
				screen.getByRole("button", { name: "Show 4 more lines" }),
			).toBeInTheDocument();
		});

		it("names one folded line in the singular", () => {
			showLongExcerpt(numberedLines(11));

			expect(
				screen.getByRole("button", { name: "Show 1 more line" }),
			).toBeInTheDocument();
		});

		it("shows an excerpt of exactly 10 lines whole, with nothing to open", () => {
			const { container } = showLongExcerpt(numberedLines(10));

			expect(textsOf(container, EXCERPT_CODE)).toEqual(numberedLines(10));
			expect(
				screen.queryByRole("button", { name: /more line|fewer lines/ }),
			).not.toBeInTheDocument();
		});
	});
});
