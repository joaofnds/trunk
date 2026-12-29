import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { FakeTabReview } from "../../__tests__/helpers/toolbar/fake-tab-review.svelte.js";
import { showReviewButtons } from "../../__tests__/helpers/toolbar/shown-review-buttons.js";
import { WindowReview } from "../../lib/review/window-review.svelte.js";
import ReviewButtons from "./ReviewButtons.svelte";

beforeEach(() => {
	RepositoryReadHost.untilTestEnds();
});

let review: WindowReview;

beforeEach(() => {
	review = new WindowReview();
});

describe(ReviewButtons, () => {
	it("open the review on click", async () => {
		showReviewButtons(review);

		await fireEvent.click(screen.getByRole("button", { name: /Review/ }));

		expect(review.open).toBe(true);
	});

	it("shows active state while the review panel is on show", () => {
		review.setOpen(true);
		showReviewButtons(review);
		const button = screen.getByRole("button", { name: /Review/ });
		expect(button).toHaveAttribute("aria-pressed", "true");
	});

	it("shows inactive state when a diff is showing inside an active review", () => {
		review.setOpen(true);
		review.join(new FakeTabReview("diff"));
		showReviewButtons(review);
		const button = screen.getByRole("button", { name: /Review/ });

		expect(button).toHaveAttribute("aria-pressed", "false");
	});

	it("go back to the panel when clicked while a diff is showing in review", async () => {
		review.setOpen(true);
		review.join(new FakeTabReview("diff"));
		showReviewButtons(review);
		const button = screen.getByRole("button", { name: /Review/ });

		await fireEvent.click(button);

		expect(review.open).toBe(true);
		expect(button).toHaveAttribute("aria-pressed", "true");
	});

	it("end the review when clicked while the review panel is showing", async () => {
		review.setOpen(true);
		review.join(new FakeTabReview("panel"));
		showReviewButtons(review);

		await fireEvent.click(screen.getByRole("button", { name: /Review/ }));

		expect(review.open).toBe(false);
	});

	it("announces no group, since each of its buttons stands alone", () => {
		showReviewButtons(review);

		expect(screen.queryByRole("group")).toBeNull();
	});

	it("shows the current-view count on the review filter badge", () => {
		showReviewButtons(review, { view: 3 });
		expect(screen.getByText("3")).toBeInTheDocument();
	});

	it("hides the review filter badge when the view count is zero", () => {
		showReviewButtons(review);
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});
		expect(within(threadsButton).queryByRole("img")).toBeNull();
	});

	it("shows the review-comment count on the Review button badge", () => {
		showReviewButtons(review, { total: 4 });
		const button = screen.getByRole("button", { name: /Review/ });
		expect(within(button).getByRole("img")).toHaveTextContent(/^4$/);
	});

	it("draws the count in the most urgent thread's color", () => {
		showReviewButtons(review, { total: 4, totalTone: "stale" });

		const badge = within(
			screen.getByRole("button", { name: /Review/ }),
		).getByRole("img");

		expect(badge.style.getPropertyValue("--thread-tone")).toBe(
			"var(--color-thread-stale)",
		);
	});

	it("hides the Review button badge when review-comment count is zero", () => {
		showReviewButtons(review);
		const button = screen.getByRole("button", { name: /Review/ });
		expect(within(button).queryByRole("img")).toBeNull();
	});

	it("renders distinct badges for the view and total counts", () => {
		showReviewButtons(review, { view: 2, total: 4 });
		const threadsButton = screen.getByRole("button", {
			name: "Hide review threads",
		});
		const reviewButton = screen.getByRole("button", { name: /Review/ });

		expect(within(threadsButton).getByRole("img")).toHaveTextContent(/^2$/);
		expect(within(reviewButton).getByRole("img")).toHaveTextContent(/^4$/);
	});

	it("keeps badge accessible names neutral when tone is only visual priority", () => {
		showReviewButtons(review, {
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

	it("presses the toggle on while threads show", () => {
		showReviewButtons(review);

		expect(
			screen.getByRole("button", { name: "Hide review threads" }),
		).toHaveAttribute("aria-pressed", "true");
	});

	it("presses the toggle off when review threads are hidden", () => {
		review.setThreadsHidden(true);
		showReviewButtons(review);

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
			review.setThreadsHidden(hidden);
			showReviewButtons(review);

			await fireEvent.click(screen.getByRole("button", { name: press }));

			expect(review.threadsHidden).toBe(!hidden);
		},
	);
});
