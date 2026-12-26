import type { DiffReview } from "../../../lib/diff/diff-review.js";
import type { ReviewComposerTarget } from "../../../lib/review/composer-target.js";
import { ReviewComposerSession } from "../../../lib/review/review-composer.svelte.js";
import { ReviewEditorStore } from "../../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../../lib/review/review-filter.js";

interface PanelReviewParts {
	readonly given: () => Partial<DiffReview>;
	readonly shownTarget: () => ReviewComposerTarget | null;
}

/** An empty review that takes comments, but for the parts a test gives. */
export class PanelReview implements DiffReview {
	readonly #composer = new ReviewComposerSession();
	readonly #editors = new ReviewEditorStore();

	constructor(private readonly parts: PanelReviewParts) {}

	get active() {
		return this.parts.given().active ?? null;
	}

	get threads() {
		return this.parts.given().threads ?? [];
	}

	get filter() {
		return this.parts.given().filter ?? ALL_THREADS;
	}

	get takesComments() {
		return this.parts.given().takesComments ?? true;
	}

	get composer() {
		return this.parts.given().composer ?? this.#composer;
	}

	get composerTarget() {
		return this.parts.given().composerTarget ?? this.parts.shownTarget();
	}

	get editorFor(): DiffReview["editorFor"] {
		return (
			this.parts.given().editorFor ??
			((thread) => this.#editors.thread(thread.review_id, "diff", thread.id))
		);
	}
}
