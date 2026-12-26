import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { commentPills } from "../__tests__/helpers/comment-pills.js";
import { tooltipOver } from "../__tests__/helpers/hovered-tooltip.js";
import type { ReviewTally } from "../lib/review/review-filter.js";
import CommentBadge from "./CommentBadge.svelte";

function pillsOf(tally: ReviewTally): string[] {
	const { container } = render(CommentBadge, { props: { tally } });
	return commentPills(container);
}

describe("CommentBadge", () => {
	it("is an image named by its count and their state for assistive tech", () => {
		render(CommentBadge, { props: { tally: { open: 3 } } });

		expect(
			screen.getByRole("img", { name: "3 open review comments" }),
		).toHaveTextContent("3");
	});

	it("names a single comment in the singular", () => {
		render(CommentBadge, { props: { tally: { done: 1 } } });

		expect(
			screen.getByRole("img", { name: "1 done review comment" }),
		).toBeInTheDocument();
	});

	it("says the same under the pointer, since its color alone shows the state", () => {
		render(CommentBadge, { props: { tally: { addressed: 2 } } });

		expect(tooltipOver(screen.getByRole("img"))).toBe(
			"2 addressed review comments",
		);
	});

	it.each([[null], [{}]])("renders nothing for the tally %j", (tally) => {
		const { container } = render(CommentBadge, { props: { tally } });

		expect(container.textContent).toBe("");
	});

	it("draws in the tone of the state it counts", () => {
		expect(pillsOf({ done: 2 })).toEqual(["2 done"]);
	});

	it("splits the count into a pill per state it holds, most urgent first", () => {
		expect(pillsOf({ addressed: 1, open: 2 })).toEqual([
			"2 open",
			"1 addressed",
		]);
	});

	it("names each state's share when it splits", () => {
		render(CommentBadge, { props: { tally: { open: 2, addressed: 1 } } });

		expect(
			screen.getByRole("img", {
				name: "3 review comments, 2 open and 1 addressed",
			}),
		).toBeInTheDocument();
	});

	it("draws the message glyph once, on the first pill", () => {
		render(CommentBadge, { props: { tally: { open: 2, addressed: 1 } } });

		const glyphs = screen
			.getAllByTestId("comment-badge-pill")
			.map((pill) => pill.querySelector("svg") !== null);

		expect(glyphs).toEqual([true, false]);
	});
});
