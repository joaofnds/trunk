import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import {
	lineComment,
	linesTenAndEleven,
	showThread,
} from "../../__tests__/helpers/thread-card.js";
import {
	EXCERPT,
	THREAD_FILE,
	THREAD_SCOPE,
} from "../../__tests__/helpers/thread-parts.js";
import type { Thread } from "../../lib/command-replies.js";
import ThreadCard from "./ThreadCard.svelte";

const onThePinnedLine = new ThreadBuilder({
	id: aThreadId("c2"),
	cached_excerpt: "const answer = 42;",
})
	.pinnedTo({
		file_path: "src/untouched.ts",
		block: "const answer = 42;",
		start_line: 1,
	})
	.build();
const onTheFile = lineComment
	.with({ whole_file: true, cached_excerpt: null })
	.onLines({
		...linesTenAndEleven,
		source: "FullFile",
		start_line: 1,
		end_line: 609,
	})
	.build();
const onTheCommit = lineComment
	.with({ anchor: null, cached_excerpt: null })
	.build();

describe(ThreadCard, () => {
	describe("in the review panel", () => {
		it.each([
			{
				place: "the lines a diff comment is on",
				thread: lineComment.build(),
				named: "src/foo.ts:L10-L11",
			},
			{
				place: "the lines a comment on a file's text was pinned to",
				thread: onThePinnedLine,
				named: "src/untouched.ts:L1-L1",
			},
			{
				place: "the lines that text is on now",
				thread: { ...onThePinnedLine, resolved_start_line: 7 },
				named: "src/untouched.ts:L7-L7",
			},
			{
				place: "a file with no lines for a comment on all of it",
				thread: onTheFile,
				named: "src/foo.ts",
			},
		])("names $place", ({ thread, named }) => {
			const { container } = showThread(thread);

			expect(container.querySelector(THREAD_FILE)?.textContent).toBe(named);
		});
	});

	describe("under its file in the panel", () => {
		it.each([
			{
				place: "the lines",
				thread: lineComment.build(),
				named: "Lines 10–11",
			},
			{
				place: "a single line",
				thread: lineComment
					.onLines({ ...linesTenAndEleven, end_line: 10 })
					.build(),
				named: "Line 10",
			},
			{ place: "the whole file", thread: onTheFile, named: "Whole file" },
			{ place: "the whole commit", thread: onTheCommit, named: "Whole commit" },
		])("names $place without the file", ({ thread, named }) => {
			const { container } = showThread(thread, { scoped: true });

			expect(container.querySelector(THREAD_SCOPE)).toHaveTextContent(named);
			expect(screen.queryByText("src/foo.ts")).not.toBeInTheDocument();
		});

		it("titles its lines with the file and the lines they open", () => {
			showThread(lineComment.build(), {
				scoped: true,
				jumpable: true,
				onjump: () => {},
			});

			expect(
				getByTooltip(document.body, "src/foo.ts:L10-L11"),
			).toHaveTextContent("Lines 10–11");
		});

		it("titles the whole file with the file it opens", () => {
			showThread(onTheFile, { scoped: true, onjump: () => {} });

			expect(getByTooltip(document.body, "src/foo.ts")).toHaveTextContent(
				"Whole file",
			);
		});

		it.each([
			{
				place: "lines pinned to a file's text",
				name: "Line 1",
				thread: onThePinnedLine,
			},
			{ place: "the whole file", name: "Whole file", thread: onTheFile },
		])("opens the code of $place", async ({ name, thread }) => {
			const jumped: Thread[] = [];
			showThread(thread, {
				scoped: true,
				jumpable: true,
				onjump: (to) => jumped.push(to),
			});

			await press(name);

			expect(jumped).toEqual([thread]);
		});

		it("refuses to open code that is gone", () => {
			showThread(lineComment.build(), {
				scoped: true,
				jumpable: true,
				onjump: () => {},
				orphaned: true,
				orphanLabel: "commit gone",
			});

			expect(
				screen.getByRole("button", { name: "Lines 10–11" }),
			).toBeDisabled();
		});
	});

	describe("inside the diff", () => {
		it("names its lines and its review, since the diff shows the file", () => {
			const comment = lineComment.build();

			showThread(comment, { variant: "inline" });

			const header = screen.getByRole("banner");
			expect(
				getByTooltip(document.body, "src/foo.ts:L10-L11"),
			).toHaveTextContent("Comment on lines 10–11");
			expect(header).toHaveTextContent(comment.review_id);
			expect(header).not.toHaveTextContent("src/foo.ts");
		});

		it("names the whole file", () => {
			showThread(onTheFile, { variant: "inline" });

			expect(getByTooltip(document.body, "src/foo.ts")).toHaveTextContent(
				"Whole file",
			);
		});

		it("sets its review quieter than its lines, as plain text", () => {
			const comment = lineComment.build();

			showThread(comment, { variant: "inline" });

			const review = getByTooltip(document.body, `Review ${comment.review_id}`);
			expect(review).toHaveClass("text-text-subtle");
			expect(review.tagName).toBe("SPAN");
			expect(review).not.toHaveClass("border");
		});

		it("lets the pointer reach the tooltips on its lines and its review", () => {
			const comment = lineComment.build();

			showThread(comment, { variant: "inline" });

			expect(getByTooltip(document.body, "src/foo.ts:L10-L11")).toHaveClass(
				"pointer-events-auto",
			);
			expect(
				getByTooltip(document.body, `Review ${comment.review_id}`),
			).toHaveClass("pointer-events-auto");
		});

		it("leaves out the excerpt, since the code sits right above it", () => {
			showThread(lineComment.build(), { variant: "inline" });

			expect(screen.queryByText("const x = 2;")).not.toBeInTheDocument();
		});
	});

	describe("when its code moved on", () => {
		it("says why the code cannot be opened", () => {
			showThread(lineComment.build(), {
				orphaned: true,
				orphanLabel: "commit gone",
			});

			expect(screen.getByText("Commit gone")).toBeVisible();
		});

		it("still shows the code it was written on", () => {
			showThread(
				{ ...onThePinnedLine, stale: true },
				{ orphaned: true, orphanLabel: "code gone" },
			);

			expect(screen.getByText("const answer = 42;")).toBeInTheDocument();
		});

		it("dims the code it was written on", () => {
			const { container } = showThread(
				lineComment.with({ stale: true }).build(),
			);

			expect(container.querySelector(EXCERPT)).toHaveClass(
				"comment-card-diff-dim",
			);
		});

		it.each(["open", "addressed", "done", "dismissed"] as const)(
			"marks a stale %s thread",
			(state) => {
				showThread(lineComment.with({ state, stale: true }).build());

				expect(screen.getByText("Stale")).toBeInTheDocument();
			},
		);

		it("marks no thread whose code is where it was", () => {
			showThread(lineComment.with({ stale: false }).build());

			expect(screen.queryByText("Stale")).not.toBeInTheDocument();
		});
	});
});
