import type { TabReview } from "../../../lib/review/window-review.svelte.js";

export class FakeTabReview implements TabReview {
	readonly onScreen = true;
	#shows: "panel" | "diff";

	constructor(shows: "panel" | "diff") {
		this.#shows = $state(shows);
	}

	get showsPanel(): boolean {
		return this.#shows === "panel";
	}

	showPanel(): void {
		this.#shows = "panel";
	}

	beforeReviewOpens(): void {}

	afterReviewClosesElsewhere(): void {}
}
