type Shown = "panel" | "code";

export class ReviewSession {
	#shows = $state<Shown | null>(null);

	/** What review mode shows, or null outside it. */
	get shows(): Shown | null {
		return this.#shows;
	}

	enter(): void {
		this.#shows = "panel";
	}

	leave(): void {
		this.#shows = null;
	}

	showPanel(): void {
		this.#show("panel");
	}

	showDiff(): void {
		this.#show("code");
	}

	#show(shown: Shown): void {
		if (this.#shows !== null) this.#shows = shown;
	}
}
