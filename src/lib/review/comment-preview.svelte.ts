import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { Markup } from "../markup.js";

interface Preview {
	readonly text: string;
	/** The text as it will render, or null while it is being rendered and where
	 *  there is none. */
	readonly html: Markup | null;
}

/**
 * The comment as it will render, on show in place of the text the reader
 * writes. The backend renders it, as it does a submitted comment, so the two
 * cannot disagree. Construct during component initialisation.
 */
export class CommentPreview {
	readonly #text: () => string;
	#shown = $state.raw<Preview | null>(null);

	constructor(text: () => string) {
		this.#text = text;
		// Submitting or cancelling a reply clears the draft while leaving its
		// editor mounted.
		$effect(() => {
			if (this.#shown !== null && this.#shown.text !== text()) this.close();
		});
	}

	get open(): boolean {
		return this.#shown !== null;
	}

	get html(): Markup | null {
		return this.#shown?.html ?? null;
	}

	close(): void {
		this.#shown = null;
	}

	async show(): Promise<void> {
		const text = this.#text();
		const rendering: Preview = { text, html: null };
		this.#shown = rendering;
		if (text.trim() === "") return;

		try {
			const html = await safeInvoke("render_comment_preview", { text });
			if (this.#shown === rendering) this.#shown = { text, html };
		} catch (error) {
			if (this.#shown !== rendering) return;

			reportErrorToast(error, "Preview failed");
			this.close();
		}
	}
}
