type Shown = "panel" | "code";

export class ReviewSession {
	#shown = $state<Shown>("panel");

	constructor(private readonly open: () => boolean) {}

	/** What review mode shows, or null outside it. */
	get shows(): Shown | null {
		return this.open() ? this.#shown : null;
	}

	showPanel(): void {
		this.#shown = "panel";
	}

	showDiff(): void {
		this.#shown = "code";
	}
}
