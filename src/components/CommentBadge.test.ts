import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import type { ReviewTally } from "../lib/review/review-filter.js";
import CommentBadge from "./CommentBadge.svelte";

function pillsOf(tally: ReviewTally): Element[] {
	const { container } = render(CommentBadge, { props: { tally } });
	return Array.from(container.querySelectorAll(".comment-badge-pill"));
}

describe("CommentBadge", () => {
	it("is an image named by its count for assistive tech", () => {
		render(CommentBadge, { props: { tally: { open: 3 } } });

		expect(
			screen.getByRole("img", { name: "3 review comments" }),
		).toHaveTextContent("3");
	});

	it("names a single comment in the singular", () => {
		render(CommentBadge, { props: { tally: { open: 1 } } });

		expect(
			screen.getByRole("img", { name: "1 review comment" }),
		).toBeInTheDocument();
	});

	it.each([[null], [{}]])("renders nothing for the tally %j", (tally) => {
		const { container } = render(CommentBadge, { props: { tally } });

		expect(container.textContent).toBe("");
	});

	it("draws in the tone of the state it counts", () => {
		const [pill] = pillsOf({ done: 2 });

		expect(pill).toHaveClass("tone-done");
	});

	it("splits the count into a pill per state it holds, most urgent first", () => {
		const pills = pillsOf({ addressed: 1, open: 2 });

		expect(pills.map((pill) => pill.textContent?.trim())).toEqual(["2", "1"]);
		expect(pills[0]).toHaveClass("tone-open");
		expect(pills[1]).toHaveClass("tone-addressed");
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
		const pills = pillsOf({ open: 2, addressed: 1 });

		expect(pills.map((pill) => pill.querySelector("svg") !== null)).toEqual([
			true,
			false,
		]);
	});
});
