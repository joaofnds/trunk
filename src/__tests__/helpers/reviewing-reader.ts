import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { press } from "./press-button.js";
import { repliesShown } from "./replies-shown.js";
import { RepoViewSelection } from "./repo-view-selection.js";
import { TwoReviews } from "./two-reviews.js";

const MOUSE = { back: 3, forward: 4 } as const;
const KEY = { back: "[", forward: "]" } as const;

type Way = keyof typeof MOUSE;

/** A reader in the review of a repository whose window enters and leaves review
 *  mode when the repository's view asks, as the app's does. */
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
		await view.rerender({
			onenterreview: () => void view.rerender({ reviewActive: true }),
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});
		await reader.toggleReview(true);

		return reader;
	}

	/** Presses the toolbar's Review button. */
	async toggleReview(open: boolean): Promise<void> {
		await this.view.rerender({ reviewActive: open });
		await this.reviews.settle();
	}

	async followCommit(): Promise<void> {
		await press("Jump to commit first");
		await this.focusLeavesPanel();
	}

	/** Opens the code the only thread is about. */
	async openCode(): Promise<void> {
		await this.reviews.openThread();
		await this.focusLeavesPanel();
	}

	async pressMouse(way: Way): Promise<void> {
		await fireEvent.mouseUp(window, { button: MOUSE[way] });
		await this.arrive();
	}

	/** Presses the key that goes `way` on a Mac, with nothing focused. */
	async pressKey(way: Way): Promise<void> {
		await fireEvent.keyDown(window, { key: KEY[way], metaKey: true });
		await this.arrive();
	}

	get onReview(): boolean {
		return screen.queryByRole("region", { name: "Review threads" }) !== null;
	}

	/** The part of the review panel that scrolls. */
	get threads(): HTMLElement {
		const body = screen
			.getByRole("region", { name: "Review threads" })
			.querySelector<HTMLElement>(".review-body");
		if (!body) throw new Error("the review panel has no threads to scroll");

		return body;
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
