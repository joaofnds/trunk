import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import { copiedCode } from "../../lib/code-copy.js";
import type { Anchor, Thread } from "../../lib/command-replies.js";
import ThreadExcerpt from "./ThreadExcerpt.svelte";

const anchor: Anchor = {
	commit_oid: "abc123",
	file_path: "src/foo.ts",
	source: "Diff",
	side: "New",
	start_line: 10,
	end_line: 11,
};
const comment: Thread = aThread({
	anchor,
	cached_excerpt: "+const x = 2;\n const y = 3;",
});

function renderExcerpt({ thread = comment, dimmed = false } = {}) {
	return render(ThreadExcerpt, { props: { thread, dimmed } });
}

function linesOf(count: number): string[] {
	return Array.from({ length: count }, (_, at) => `line ${at + 1}`);
}

describe("ThreadExcerpt", () => {
	it("numbers its lines beside the code", () => {
		const { container } = renderExcerpt();

		const numbers = Array.from(container.querySelectorAll(".diff-number")).map(
			(n) => n.textContent,
		);
		expect(numbers).toEqual(["10", "11"]);
	});

	it("draws nothing for a thread that saved no code", () => {
		const { container } = renderExcerpt({
			thread: { ...comment, cached_excerpt: null },
		});

		expect(container.querySelector(".comment-card-diff")).toBeNull();
	});

	it("colours the excerpt's code by the spans the backend sends", () => {
		const { container } = renderExcerpt({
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
			container.querySelector(".comment-card-diff .syn-keyword"),
		).toHaveTextContent("let");
	});

	describe("copying an excerpt", () => {
		afterEach(() => {
			document.getSelection()?.removeAllRanges();
		});

		it("copies a full-file excerpt's lines without its unchanged-lines marker", () => {
			const { container } = renderExcerpt({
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
			const lines = container.querySelectorAll(".comment-card-diff .diff-code");
			const first = lines[0]?.firstChild;
			const last = lines[2]?.firstChild;
			const selection = document.getSelection();
			if (!first || !last || !selection)
				throw new Error("No excerpt to select");

			selection.setBaseAndExtent(first, 0, last, 1);

			expect(copiedCode(selection)).toBe("a\nb");
		});
	});

	describe("capping a long excerpt at 10 lines", () => {
		const long = linesOf(25);
		// jsdom lays nothing out, so it has no scrollIntoView to call.
		const original = Element.prototype.scrollIntoView;
		const scrolled = vi.fn();
		beforeEach(() => {
			scrolled.mockReset();
			Element.prototype.scrollIntoView = scrolled;
		});
		afterEach(() => {
			Element.prototype.scrollIntoView = original;
		});

		function excerptCode(container: HTMLElement): (string | null)[] {
			return Array.from(
				container.querySelectorAll(".comment-card-diff .diff-code"),
			).map((n) => n.textContent);
		}

		function renderLong(excerpt: string[]) {
			return renderExcerpt({
				thread: {
					...comment,
					anchor: { ...anchor, start_line: 1, end_line: excerpt.length },
					cached_excerpt: excerpt.map((line) => `+${line}`).join("\n"),
				},
			});
		}

		it("shows its first 10 lines and how many more it holds", () => {
			const { container } = renderLong(long);

			expect(excerptCode(container)).toEqual(long.slice(0, 10));
			expect(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			).toBeInTheDocument();
		});

		it("shows every line once asked", async () => {
			const { container } = renderLong(long);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			);

			expect(excerptCode(container)).toEqual(long);
		});

		it("folds back to its first 10 lines", async () => {
			const { container } = renderLong(long);
			await fireEvent.click(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show fewer lines" }),
			);

			expect(excerptCode(container)).toEqual(long.slice(0, 10));
		});

		it("brings its control back into view once folded, so the reader stays on the card", async () => {
			const { container } = renderLong(long);
			const rowsAtScroll: number[] = [];
			scrolled.mockImplementation(() => {
				rowsAtScroll.push(excerptCode(container).length);
			});
			await fireEvent.click(
				screen.getByRole("button", { name: "Show 15 more lines" }),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Show fewer lines" }),
			);
			await tick();

			expect(scrolled.mock.contexts).toEqual([
				screen.getByRole("button", { name: "Show 15 more lines" }),
			]);
			expect(rowsAtScroll).toEqual([10]);
		});

		it("counts lines of code, not an unchanged-lines marker, toward its 10 and its rest", () => {
			const { container } = renderExcerpt({
				thread: {
					...comment,
					anchor: {
						...anchor,
						source: "FullFile",
						start_line: 1,
						end_line: 320,
					},
					cached_excerpt: [
						...linesOf(4),
						"\u2026 300 lines unchanged \u2026",
						...linesOf(10),
					].join("\n"),
				},
			});

			expect(excerptCode(container)).toHaveLength(11);
			expect(
				screen.getByRole("button", { name: "Show 4 more lines" }),
			).toBeInTheDocument();
		});

		it("names one folded line in the singular", () => {
			renderLong(linesOf(11));

			expect(
				screen.getByRole("button", { name: "Show 1 more line" }),
			).toBeInTheDocument();
		});

		it("shows an excerpt of exactly 10 lines whole, with nothing to open", () => {
			const { container } = renderLong(linesOf(10));

			expect(excerptCode(container)).toEqual(linesOf(10));
			expect(
				screen.queryByRole("button", { name: /more line|fewer lines/ }),
			).not.toBeInTheDocument();
		});
	});
});
