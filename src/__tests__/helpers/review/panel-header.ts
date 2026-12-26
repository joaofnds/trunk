import { screen } from "@testing-library/svelte";
import type { Review } from "../../../lib/command-replies.js";
import { aReview } from "../review-fixture.js";
import { commitThread, type ReviewPanelHost } from "../review-panel-host.js";

export const THREADS = [commitThread("t1", "a note")];

export function panelTitle(): HTMLElement {
	return screen.getByRole("heading", { level: 1 });
}

export function panelHeader(): HTMLElement {
	return panelTitle().closest("header") as HTMLElement;
}

export async function showReviewWithThreads(
	host: ReviewPanelHost,
	review: Review,
): Promise<void> {
	host.holds({ threads: THREADS, reviews: [aReview(), review] });
	await host.open();
	await host.pick(review.id);
}
