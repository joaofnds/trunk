import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import {
	lineComment,
	showInlineThread,
	wholeFileComment,
} from "../../__tests__/helpers/review/thread-card.js";
import InlineThread from "./InlineThread.svelte";

describe(InlineThread, () => {
	it("names its lines and its review, since the diff shows the file", () => {
		const comment = lineComment.build();

		showInlineThread(comment);

		const header = screen.getByRole("banner");
		expect(getByTooltip(document.body, "src/foo.ts:L10-L11")).toHaveTextContent(
			"Comment on lines 10–11",
		);
		expect(header).toHaveTextContent(comment.review_id);
		expect(header).not.toHaveTextContent("src/foo.ts");
	});

	it("names the whole file", () => {
		showInlineThread(wholeFileComment);

		expect(getByTooltip(document.body, "src/foo.ts")).toHaveTextContent(
			"Whole file",
		);
	});

	it("sets its review quieter than its lines, as plain text", () => {
		const comment = lineComment.build();

		showInlineThread(comment);

		const review = getByTooltip(document.body, `Review ${comment.review_id}`);
		expect(review).toHaveClass("text-text-subtle");
		expect(review.tagName).toBe("SPAN");
		expect(review).not.toHaveClass("border");
	});

	it("lets the pointer reach the tooltips on its lines and its review", () => {
		const comment = lineComment.build();

		showInlineThread(comment);

		expect(getByTooltip(document.body, "src/foo.ts:L10-L11")).toHaveClass(
			"pointer-events-auto",
		);
		expect(
			getByTooltip(document.body, `Review ${comment.review_id}`),
		).toHaveClass("pointer-events-auto");
	});

	it("leaves out the excerpt, since the code sits right above it", () => {
		showInlineThread(lineComment.build());

		expect(screen.queryByText("const x = 2;")).not.toBeInTheDocument();
	});

	it("marks a thread whose code moved on", () => {
		showInlineThread(lineComment.with({ stale: true }).build());

		expect(screen.getByText("Stale")).toBeInTheDocument();
	});

	it("names the side its lines are on where the diff has two", () => {
		showInlineThread(lineComment.build(), { split: true });

		expect(getByTooltip(document.body, "src/foo.ts:L10-L11")).toHaveTextContent(
			"Comment on after lines 10–11",
		);
	});

	it.each([
		{ attachment: "active-edge" as const, tone: "text-info" },
		{ attachment: "edge" as const, tone: "text-text-strong" },
	])("names its range in $tone on the $attachment", ({ attachment, tone }) => {
		showInlineThread(lineComment.build(), { attachment });

		expect(screen.getByText("Comment on lines 10–11")).toHaveClass(tone);
	});

	it("is named by its range where it is joined to its lines", () => {
		showInlineThread(lineComment.build(), { attachment: "edge", split: true });

		expect(
			screen.getByRole("article", { name: "Comment on after lines 10–11" }),
		).toBeInTheDocument();
		expect(screen.queryByText(lineComment.build().review_id)).toBeNull();
	});
});
