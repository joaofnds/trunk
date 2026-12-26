import { screen, within } from "@testing-library/svelte";
import type { Review } from "../../../lib/command-replies.js";
import { aReview } from "../review-fixture.js";
import type { ReviewPanelHost } from "../review-panel-host.js";

export const NO_REVIEWS = "No reviews in this repository";

export function headline(name: string): HTMLElement | null {
	return screen.queryByRole("heading", { name });
}

export function newReviewButton(): HTMLElement {
	return within(screen.getByRole("region", { name: NO_REVIEWS })).getByRole(
		"button",
		{ name: "New review" },
	);
}

export async function showReview(
	host: ReviewPanelHost,
	review: Review,
): Promise<void> {
	host.holds({ reviews: [aReview(), review] });
	await host.open();
	await host.pick(review.id);
}

export function holdTheirReview(host: ReviewPanelHost): void {
	host.holdNextReply("read_review");
}
