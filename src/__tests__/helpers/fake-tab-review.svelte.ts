import type { TabReview } from "../../lib/review/window-review.svelte.js";

/** The review of a tab that draws nothing. */
export class FakeTabReview implements TabReview {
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
}
