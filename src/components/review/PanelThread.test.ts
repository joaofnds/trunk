import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	lineComment,
	linesTenAndEleven,
	pinnedComment,
	showThread,
	wholeFileComment,
} from "../../__tests__/helpers/review/thread-card.js";
import { EXCERPT, THREAD_SCOPE } from "../../__tests__/helpers/thread-parts.js";
import type { Thread } from "../../lib/command-replies.js";
import PanelThread from "./PanelThread.svelte";

describe(PanelThread, () => {
	describe("where it says its thread is", () => {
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
			{
				place: "the line its text is on now",
				thread: { ...pinnedComment, resolved_start_line: 7 },
				named: "Line 7",
			},
			{
				place: "the whole file",
				thread: wholeFileComment,
				named: "Whole file",
			},
			{
				place: "the whole commit",
				thread: lineComment
					.with({ anchor: null, cached_excerpt: null })
					.build(),
				named: "Whole commit",
			},
		])("names $place without the file", ({ thread, named }) => {
			const { container } = showThread(thread);

			expect(container.querySelector(THREAD_SCOPE)).toHaveTextContent(named);
			expect(screen.queryByText("src/foo.ts")).not.toBeInTheDocument();
		});

		it("titles its lines with the file and the lines they open", () => {
			showThread(lineComment.build());

			expect(
				getByTooltip(document.body, "src/foo.ts:L10-L11"),
			).toHaveTextContent("Lines 10–11");
		});

		it("titles the whole file with the file it opens", () => {
			showThread(wholeFileComment);

			expect(getByTooltip(document.body, "src/foo.ts")).toHaveTextContent(
				"Whole file",
			);
		});

		it.each([
			{
				place: "lines pinned to a file's text",
				name: "Line 1",
				thread: pinnedComment,
			},
			{ place: "the whole file", name: "Whole file", thread: wholeFileComment },
		])("opens the code of $place", async ({ name, thread }) => {
			const jumped: Thread[] = [];
			showThread(thread, { onjump: (to) => jumped.push(to) });

			await press(name);

			expect(jumped).toEqual([thread]);
		});

		it("opens nothing for the whole commit", () => {
			showThread(lineComment.with({ anchor: null }).build());

			expect(
				screen.queryByRole("button", { name: "Whole commit" }),
			).not.toBeInTheDocument();
		});
	});

	it.each([
		{ focused: true, cursorShown: true, ringed: true },
		{ focused: true, cursorShown: false, ringed: false },
		{ focused: false, cursorShown: true, ringed: false },
	])(
		"rings the card: $ringed, while the cursor is on it: $focused, and drawn: $cursorShown",
		({ focused, cursorShown, ringed }) => {
			showThread(lineComment.build(), { focused, cursorShown });

			expect(screen.getByRole("article").hasAttribute("data-cursor")).toBe(
				ringed,
			);
		},
	);

	describe("when its code moved on", () => {
		it("refuses to open code that is gone", () => {
			showThread(lineComment.build(), { orphanReason: "Commit gone" });

			expect(
				screen.getByRole("button", { name: "Lines 10–11" }),
			).toBeDisabled();
		});

		it("says why the code cannot be opened", () => {
			showThread(lineComment.build(), { orphanReason: "Commit gone" });

			expect(screen.getByText("Commit gone")).toBeVisible();
		});

		it("still shows the code it was written on", () => {
			showThread(
				{ ...pinnedComment, stale: true },
				{ orphanReason: "Code gone" },
			);

			expect(screen.getByText("const answer = 42;")).toBeInTheDocument();
		});

		it.each([
			{ code: "stale", stale: true, orphanReason: null },
			{ code: "gone", stale: false, orphanReason: "Code gone" },
		])(
			"dims the code it was written on once $code",
			({ stale, orphanReason }) => {
				const { container } = showThread(lineComment.with({ stale }).build(), {
					orphanReason,
				});

				expect(container.querySelector(EXCERPT)).toHaveClass(
					"comment-card-diff-dim",
				);
			},
		);

		it("leaves the code it was written on whole while it stands", () => {
			const { container } = showThread(lineComment.build());

			expect(container.querySelector(EXCERPT)).not.toHaveClass(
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
