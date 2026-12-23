interface LeftReviewView {
	/** Whether the tab is in review mode, with the panel or a diff on show. */
	readonly open: () => boolean;
	readonly panelShown: () => boolean;
	readonly diffOpen: () => boolean;
	readonly showPanel: () => void;
	readonly showDiff: () => void;
	readonly enter: () => void;
	readonly leave: () => void;
}

/** The way back to the review from the commit or the code it led the reader to,
 *  and forward to there again. Both stay mounted under the review, so each is
 *  found as it was left. Construct during component initialisation. */
export class LeftReview {
	#leftForCommit = $state(false);
	/** What the reader went back from. */
	#ahead = $state.raw<"commit" | "diff" | null>(null);

	constructor(private readonly view: LeftReviewView) {
		// The toolbar opens and closes the review too, which ends the trip.
		$effect(() => {
			if (view.open()) this.#leftForCommit = false;
			else this.#ahead = null;
		});
	}

	/** Leaves the review to show a commit in the graph. */
	leaveForCommit(): void {
		this.#leftForCommit = true;
		this.view.leave();
	}

	/** Whether a diff lies over the review panel. */
	get covered(): boolean {
		return this.view.open() && !this.view.panelShown();
	}

	get canGoBack(): boolean {
		return this.covered || this.#leftForCommit;
	}

	goBack(): void {
		if (this.covered) {
			this.#ahead = "diff";
			this.view.showPanel();
		} else {
			this.#ahead = "commit";
			this.view.enter();
		}
	}

	get canGoForward(): boolean {
		if (!this.view.panelShown()) return false;

		return (
			this.#ahead === "commit" ||
			(this.#ahead === "diff" && this.view.diffOpen())
		);
	}

	goForward(): void {
		if (this.#ahead === "diff") this.view.showDiff();
		else this.leaveForCommit();
	}
}
