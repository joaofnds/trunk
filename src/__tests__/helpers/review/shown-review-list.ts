import { render, screen } from "@testing-library/svelte";
import ReviewList from "../../../components/review/ReviewList.svelte";
import type { Review } from "../../../lib/command-replies.js";
import { openReviewComments } from "../open-review-comments.js";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { StoredReviews } from "../stored-reviews.js";
import { fieldNamed } from "../write-in.js";

export class ShownReviewList {
	readonly host = RepositoryReadHost.untilTestEnds();
	readonly #store = new StoredReviews(this.host);

	constructor() {
		this.host.accepts("delete_review", "rename_review");
	}

	static async of(...reviews: readonly Review[]): Promise<ShownReviewList> {
		const list = new ShownReviewList();
		list.#hold(reviews);
		const reviewComments = openReviewComments();
		await repliesShown();
		render(ReviewList, { props: { repoPath: "/repo", reviewComments } });

		return list;
	}

	creates(created: Review, reviews: readonly Review[]): void {
		this.host.answers("create_review", () => {
			this.#hold([...reviews, created]);

			return created.id;
		});
	}

	row({ id }: Review): HTMLElement {
		return screen.getByRole("button", { name: `Show review ${id}` });
	}

	item(review: Review): HTMLElement {
		return this.row(review).closest("li") as HTMLElement;
	}

	radio({ id }: Review): HTMLElement {
		return screen.getByRole("button", { name: `Active review ${id}` });
	}

	#hold(reviews: readonly Review[]): void {
		this.#store.hold(
			"/repo",
			reviews.map((review) => ({ review, threads: [], commits: [] })),
			reviews[0].id,
		);
	}
}

export function titleField(): HTMLTextAreaElement {
	return fieldNamed("Review title");
}
