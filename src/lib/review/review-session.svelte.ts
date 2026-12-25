export class ReviewSession {
	#active = $state(false);
	#showsDiff = $state(false);

	get active(): boolean {
		return this.#active;
	}

	get showsDiff(): boolean {
		return this.#showsDiff;
	}

	enter(): void {
		this.#active = true;
		this.showPanel();
	}

	leave(): void {
		this.#active = false;
	}

	showPanel(): void {
		this.#showsDiff = false;
	}

	showDiff(): void {
		this.#showsDiff = true;
	}
}
