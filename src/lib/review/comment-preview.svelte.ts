import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { Markup } from "../markup.js";

interface Preview {
	readonly html: Markup | null;
}

/**
 * The comment as it will render, on show in place of the text the reader
 * writes. The backend renders it, as it does a submitted comment, so the two
 * cannot disagree.
 */
export class CommentPreview {
	readonly #text: () => string;
	// Submitting or cancelling a reply clears the draft while leaving its
	// editor mounted.
	#shown = $derived.by<Preview | null>(() => {
		void this.#text();

		return null;
	});

	constructor(text: () => string) {
		this.#text = text;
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
		const rendering: Preview = { html: null };
		this.#shown = rendering;
		if (text.trim() === "") return;

		try {
			const html = await safeInvoke("render_comment_preview", { text });
			if (this.#shown === rendering) this.#shown = { html };
		} catch (error) {
			if (this.#shown !== rendering) return;

			reportErrorToast(error, "Preview failed");
			this.close();
		}
	}
}
