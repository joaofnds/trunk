import type { Attachment } from "svelte/attachments";

/** The row of the reader's line, for the one name a view draws over its rows.
 *  A row takes `mark` while its line is the reader's and it has room for the
 *  name, and there is no row while the list has none such mounted. */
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
