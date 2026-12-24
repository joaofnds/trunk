import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import ReviewButtons from "./ReviewButtons.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

/** The buttons of a view with no comments and no review open, save what a test
 *  names. */
function showReviewButtons(
	overrides: Partial<ComponentProps<typeof ReviewButtons>> = {},
) {
	render(ReviewButtons, {
		props: {
			reviewActive: false,
			reviewPanelShowing: true,
			reviewThreadsHidden: false,
			viewCommentCount: 0,
			reviewCommentCount: 0,
			viewCommentTone: null,
			reviewCommentTone: null,
			onreviewthreadshiddenchange: () => {},
			...overrides,
		},
	});
}

describe("the review buttons", () => {
	it("emits review-toggle on click", async () => {
		showReviewButtons();
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		await fireEvent.click(reviewBtn);
		expect(host.emitted).toEqual(["review-toggle"]);
	});

	it("shows active state when reviewActive is true", () => {
		showReviewButtons({ reviewActive: true });
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn).toHaveAttribute("aria-pressed", "true");
	});

	it("shows inactive state when a diff is showing inside an active review", () => {
		showReviewButtons({ reviewActive: true, reviewPanelShowing: false });
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn).toHaveAttribute("aria-pressed", "false");
	});

	it("emits review-show-panel when clicked while a diff is showing in review", async () => {
		showReviewButtons({ reviewActive: true, reviewPanelShowing: false });
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		await fireEvent.click(reviewBtn);
		expect(host.emitted).toEqual(["review-show-panel"]);
	});

	it("emits review-toggle when clicked while the review panel is showing", async () => {
		showReviewButtons({ reviewActive: true });
		const reviewBtn = screen.getByRole("button", { name: /Review/ });
		await fireEvent.click(reviewBtn);
		expect(host.emitted).toEqual(["review-toggle"]);
	});

	it("shows the current-view count on the review filter badge", () => {
		showReviewButtons({ viewCommentCount: 3 });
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
		showReviewButtons({ reviewCommentCount: 4 });
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn.querySelector(".toolbar-badge")?.textContent).toBe("4");
	});

	it("hides the Review button badge when review-comment count is zero", () => {
		showReviewButtons();
		const btn = screen.getByRole("button", { name: /Review/ });
		expect(btn.querySelector(".toolbar-badge")).toBeNull();
	});

	it("renders distinct badges for the view and total counts", () => {
		showReviewButtons({ viewCommentCount: 2, reviewCommentCount: 4 });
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
			viewCommentCount: 2,
			viewCommentTone: "open",
			reviewCommentCount: 2,
			reviewCommentTone: "addressed",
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
		showReviewButtons({ reviewThreadsHidden: true });
		const threadsButton = screen.getByRole("button", {
			name: "Show review threads",
		});

		expect(threadsButton.parentElement).toHaveClass("ring-border");
		expect(threadsButton.parentElement).not.toHaveClass("bg-accent-bg");
	});

	it("presses the toggle off when review threads are hidden", () => {
		showReviewButtons({ reviewThreadsHidden: true });

		expect(
			screen.getByRole("button", { name: "Show review threads" }),
		).toHaveAttribute("aria-pressed", "false");
	});

	it.each([
		{ hidden: false, press: "Hide review threads", asks: true },
		{ hidden: true, press: "Show review threads", asks: false },
	])(
		"asks for hidden $asks when $press is pressed",
		async ({ hidden, press, asks }) => {
			const asked: boolean[] = [];
			showReviewButtons({
				reviewThreadsHidden: hidden,
				onreviewthreadshiddenchange: (hide) => asked.push(hide),
			});

			await fireEvent.click(screen.getByRole("button", { name: press }));

			expect(asked).toEqual([asks]);
		},
	);
});
