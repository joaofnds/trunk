import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { reviewScroll } from "../open-review-panel.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";
import { RepoViewSelection } from "./repo-view-selection.js";
import { TwoReviews } from "./two-reviews.js";

const MOUSE = { back: 3, forward: 4 } as const;
const KEY = { back: "[", forward: "]" } as const;

type Way = keyof typeof MOUSE;

export class ReviewingReader {
	private constructor(
		readonly host: RepoViewSelection,
		private readonly reviews: TwoReviews,
		private readonly view: Awaited<
			ReturnType<RepoViewSelection["openRepository"]>
		>,
	) {}

	static async start(): Promise<ReviewingReader> {
		const host = RepoViewSelection.untilTestEnds();
		const reviews = new TwoReviews(host);
		const view = await host.openRepository();
		const reader = new ReviewingReader(host, reviews, view);
		await reader.setReviewing(true);

		return reader;
	}

	async setReviewing(open: boolean): Promise<void> {
		await this.view.setReviewing(open);
		await this.reviews.settle();
	}

	async setReviewingInAnotherTab(open: boolean): Promise<void> {
		await this.view.rerender({ tabActive: false });
		await this.setReviewing(open);
		await this.view.rerender({ tabActive: true });
		await this.reviews.settle();
	}

	async followCommit(): Promise<void> {
		await press("Jump to commit first");
		await this.focusLeavesPanel();
	}

	async openCode(): Promise<void> {
		await this.reviews.openThread();
		await this.focusLeavesPanel();
	}

	async pressMouse(way: Way): Promise<void> {
		await fireEvent.mouseUp(window, { button: MOUSE[way] });
		await this.arrive();
	}

	async pressKey(way: Way): Promise<void> {
		await fireEvent.keyDown(window, { key: KEY[way], metaKey: true });
		await this.arrive();
	}

	get onReview(): boolean {
		return screen.queryByRole("region", { name: "Review threads" }) !== null;
	}

	get threads(): HTMLElement {
		return reviewScroll();
	}

	/** A browser takes the focus off the hidden panel by the next frame. jsdom
	 *  does it on a timer of its own. */
	private async focusLeavesPanel(): Promise<void> {
		await waitFor(() => {
			if (document.activeElement !== document.body) {
				throw new Error("the hidden review panel still has the focus");
			}
		});
	}

	private async arrive(): Promise<void> {
		await tick();
		await repliesShown();
		await this.reviews.settle();
	}
}
