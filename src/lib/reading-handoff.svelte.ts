import { untrack } from "svelte";
import type { DiffNav } from "./diff-nav.js";
import type { ReadingAnchor } from "./diff-reading-place.svelte.js";
import type { ReadingLine } from "./diff-row-lookup.js";

interface ReadingHandoffView {
	/** What the diff is of, as one value. */
	subject(): string;
	/** The view of the source on show, as one value, or null while none is. */
	sourceView(): string | null;
	/** The line another subject opens at, in place of its top. */
	openAt(): ReadingLine | null;
	/** Moves around the view on show. */
	nav(): DiffNav | null;
}

/**
 * Where the next view of a diff opens. A view that replaces another of the same
 * subject opens where the reader was, and another subject at the line it is
 * asked to open at, or at its top, since its rows can reuse the same viewport.
 * Construct during component initialisation.
 */
export class ReadingHandoff {
	#anchor = $state.raw<ReadingAnchor | null>(null);
	#sourceView: string | null = null;
	#subject: string | null = null;

	constructor(private readonly view: ReadingHandoffView) {
		// The outgoing view is read before it updates or unmounts.
		$effect.pre(() => this.#handOver());
	}

	get anchor(): ReadingAnchor | null {
		return this.#anchor;
	}

	#handOver(): void {
		const subject = this.view.subject();
		const sourceView = this.view.sourceView();
		untrack(() => {
			if (this.#opensAnother(subject))
				this.#anchor = { line: this.view.openAt() };
			else if (this.#sourceView !== null && sourceView !== this.#sourceView)
				this.#anchor = this.#readingPlace();

			this.#subject = subject;
			this.#sourceView = sourceView;
		});
	}

	#opensAnother(subject: string): boolean {
		return this.#subject === null
			? this.view.openAt() !== null
			: subject !== this.#subject;
	}

	#readingPlace(): ReadingAnchor {
		const outgoing = this.view.nav();
		return {
			line: outgoing?.readingLine() ?? null,
			thread: outgoing?.readingThread(),
		};
	}
}
