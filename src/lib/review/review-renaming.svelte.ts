import type { Review, ReviewId } from "../command-replies.js";
import { registerUpdateBlocker } from "../updates/updates-context.js";
import { renameReview } from "./review-actions.js";
import { reviewTitle } from "./review-title.js";

/** The title field of the review being renamed, which keeps its review even when
 *  another one comes on show under it. Construct during component
 *  initialisation. */
export class ReviewRenaming {
	typed = $state("");
	#id = $state<ReviewId | null>(null);

	constructor(private readonly repoPath: () => string) {
		registerUpdateBlocker(() =>
			this.#id === null
				? null
				: "Finish renaming the review before restarting.",
		);
	}

	holds(review: Review): boolean {
		return this.#id === review.id;
	}

	open(review: Review): void {
		this.#id = review.id;
		this.typed = reviewTitle(review);
	}

	readonly commit = (): void => {
		const id = this.#id;
		this.#id = null;
		if (id) void renameReview(this.repoPath(), id, this.typed);
	};

	readonly press = ({ key }: KeyboardEvent): void => {
		if (key === "Enter") this.commit();
		if (key === "Escape") this.#id = null;
	};
}
