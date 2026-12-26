import type { CommentDraft } from "../../../lib/review/review-composer.svelte.js";

/** A comment draft in the state a test puts it in, and each text the user
 *  wrote into it. */
export class WrittenComment implements CommentDraft {
	#text = $state("");
	readonly busy: CommentDraft["busy"];
	readonly savable: boolean;
	readonly texts: string[] = [];

	constructor({
		text = "",
		busy = null,
		savable = true,
	}: Partial<Omit<CommentDraft, "write">> = {}) {
		this.#text = text;
		this.busy = busy;
		this.savable = savable;
	}

	get text(): string {
		return this.#text;
	}

	write(text: string): void {
		this.#text = text;
		this.texts.push(text);
	}
}
