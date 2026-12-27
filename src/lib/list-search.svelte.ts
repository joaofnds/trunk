/** The text in a search field and the entry marked in the list under it, which
 *  Enter takes. */
export class ListSearch {
	marked = $state(0);
	#text = $state("");

	constructor(private readonly showFromTop: () => void) {}

	get text(): string {
		return this.#text;
	}

	/** New text lists the best match first, so that one is marked and in view. */
	set text(text: string) {
		this.#text = text;
		this.marked = 0;
		this.showFromTop();
	}
}
