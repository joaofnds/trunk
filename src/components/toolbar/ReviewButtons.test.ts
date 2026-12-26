import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeTabReview } from "../../__tests__/helpers/fake-tab-review.svelte.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { WindowReview } from "../../lib/review/window-review.svelte.js";
import type { CommentCounts } from "../../lib/tabs/tab-states.svelte.js";
import ReviewButtons from "./ReviewButtons.svelte";

beforeEach(() => {
	RepositoryReadHost.untilTestEnds();
});

let review: WindowReview;

beforeEach(() => {
	review = new WindowReview();
});

function showReviewButtons(counted: Partial<CommentCounts> = {}) {
	render(ReviewButtons, {
		props: {
			review,
			comments: {
				view: 0,
				total: 0,
				viewTone: null,
				totalTone: null,
				...counted,
			},
		},
	});
}

describe("the review buttons", () => {
	it("open the review on click", async () => {
		showReviewButtons();

		await fireEvent.click(screen.getByRole("button", { name: /Review/ }));

		expect(review.open).toBe(true);
	});

	it("shows active state while the review panel is on show", () => {
		review.open = true;
		showReviewButtons();
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn).toHaveAttribute("aria-pressed", "true");
	});

	it("shows inactive state when a diff is showing inside an active review", () => {
		review.open = true;
		review.follow(new FakeTabReview("diff"));
		showReviewButtons();
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn).toHaveAttribute("aria-pressed", "false");
	});

	it("go back to the panel when clicked while a diff is showing in review", async () => {
		review.open = true;
		review.follow(new FakeTabReview("diff"));
		showReviewButtons();
		const button = screen.getByRole("button", { name: /Review/ });

		await fireEvent.click(button);

		expect(review.open).toBe(true);
		expect(button).toHaveAttribute("aria-pressed", "true");
	});

	it("end the review when clicked while the review panel is showing", async () => {
		review.open = true;
		review.follow(new FakeTabReview("panel"));
		showReviewButtons();

		await fireEvent.click(screen.getByRole("button", { name: /Review/ }));

		expect(review.open).toBe(false);
	});

	it("shows the current-view count on the review filter badge", () => {
		showReviewButtons({ view: 3 });
		expect(screen.getByText("3")).toBeInTheDocument();
	});

	it("hides the review filter badge when the view count is zero", () => {
		showReviewButtons();
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});
		expect(threadsButton.querySelector(".toolbar-badge")).toBeNull();
	});

	it("shows the review-comment count on the Review button badge", () => {
		showReviewButtons({ total: 4 });
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn.querySelector(".toolbar-badge")?.textContent).toBe("4");
	});

	it("draws the count in the most urgent thread's color", () => {
		showReviewButtons({ total: 4, totalTone: "stale" });

		const badge = screen
			.getByRole("button", { name: /Review/ })
			.querySelector<HTMLElement>(".toolbar-badge");

		expect(badge?.style.getPropertyValue("--thread-tone")).toBe(
			"var(--color-thread-stale)",
		);
	});

	it("hides the Review button badge when review-comment count is zero", () => {
		showReviewButtons();
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn.querySelector(".toolbar-badge")).toBeNull();
	});

	it("renders distinct badges for the view and total counts", () => {
		showReviewButtons({ view: 2, total: 4 });
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		expect(threadsButton.querySelector(".toolbar-badge")?.textContent).toBe(
			"2",
		);
		expect(reviewBtn.querySelector(".toolbar-badge")?.textContent).toBe("4");
	});

	it("keeps badge accessible names neutral when tone is only visual priority", () => {
		showReviewButtons({
			view: 2,
			viewTone: "open",
			total: 2,
			totalTone: "addressed",
		});

		expect(
			screen.getByRole("img", { name: "2 review comments in this view" }),
		).toBeInTheDocument();
		expect(
			screen.getByRole("img", { name: "2 review comments in this review" }),
		).toBeInTheDocument();
	});

	it("presses the toggle on inside the group's neutral frame while threads show", () => {
		showReviewButtons();
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});

		expect(threadsButton.parentElement).toHaveClass("ring-border");
		expect(threadsButton.parentElement).not.toHaveClass("bg-accent-bg");
		expect(threadsButton).toHaveAttribute("aria-pressed", "true");
	});

	it("frames the toggle alone, in neutral, when review threads are hidden", () => {
		review.hideThreads(true);
		showReviewButtons();
		const threadsButton = screen.getByRole("button", {
			name: "Show review threads",
		});

		expect(threadsButton.parentElement).toHaveClass("ring-border");
		expect(threadsButton.parentElement).not.toHaveClass("bg-accent-bg");
	});

	it("presses the toggle off when review threads are hidden", () => {
		review.hideThreads(true);
		showReviewButtons();

		expect(
			screen.getByRole("button", { name: "Show review threads" }),
		).toHaveAttribute("aria-pressed", "false");
	});

	it.each([
		{ hidden: false, press: "Hide review threads", outcome: "hides" },
		{ hidden: true, press: "Show review threads", outcome: "shows" },
	])(
		"$outcome the review threads when $press is pressed",
		async ({ hidden, press }) => {
			review.hideThreads(hidden);
			showReviewButtons();

			await fireEvent.click(screen.getByRole("button", { name: press }));

			expect(review.threadsHidden).toBe(!hidden);
		},
	);
});
