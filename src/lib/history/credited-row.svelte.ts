import type { Attachment } from "svelte/attachments";

export class CreditedRow {
	#element = $state.raw<HTMLElement | null>(null);

	get element(): HTMLElement | null {
		return this.#element;
	}

	readonly mark: Attachment<HTMLElement> = (row) => {
		this.#element = row;
		// The next row can take the mark before this one gives it up.
		return () => {
			if (this.#element === row) this.#element = null;
		};
	};
}
