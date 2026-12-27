import { render, screen } from "@testing-library/svelte";
import ReviewList from "../../../components/review/ReviewList.svelte";
import type { Review } from "../../../lib/command-replies.js";
import { openReviewComments } from "../open-review-comments.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { StoredReviews } from "../stored-reviews.js";
import { fieldNamed } from "../write-in.js";

export class ShownReviewList {
	readonly host = RepositoryReadHost.untilTestEnds();
	readonly #store = new StoredReviews(this.host);

	constructor() {
		this.host.accepts(
			"archive_review",
			"delete_review",
			"rename_review",
			"unarchive_review",
		);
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

	async openMenu({ id }: Review): Promise<void> {
		await press(`More actions for review ${id}`);
	}

	async rightClick(review: Review): Promise<void> {
		await this.host.openMenuOn(this.row(review));
	}

	menu(): readonly string[] {
		return this.host.contextMenu.items().map(({ label }) => label);
	}

	async choose(review: Review, action: string): Promise<void> {
		await this.openMenu(review);
		await this.host.choose(action);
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
