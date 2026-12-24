import { untrack } from "svelte";
import type { ReviewId, TrackedFile } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { FinderPurpose } from "./file-finder.js";

interface FinderReview {
	readonly activeReviewId: ReviewId | null;
	readonly shownReviewId: ReviewId | null;
}

interface FinderRequest {
	readonly repository: string;
	readonly purpose: FinderPurpose;
	/** Null until the repository's files are listed. */
	readonly files: TrackedFile[] | null;
}

interface FinderView {
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly available: (purpose: FinderPurpose) => boolean;
	/** The review a comment would go to, or null while it is still being read. */
	readonly review: () => FinderReview | null;
}

/**
 * The file finder on show, which reaches a tracked file no pending change
 * touches. It closes when what it was opened for goes: the view it belongs to,
 * or the review the picked file would be commented in.
 */
export class FileFinderRequest {
	#request = $state.raw<FinderRequest | null>(null);
	#review = $state.raw<FinderReview | null>(null);

	constructor(private readonly view: FinderView) {
		$effect(() => {
			if (this.#request === null) return;

			if (this.shown === null) this.close();
			else if (this.#review === null) this.#review = this.view.review();
		});
	}

	get shown(): FinderRequest | null {
		return this.#request !== null && this.#stillAsked(this.#request)
			? this.#request
			: null;
	}

	close() {
		this.#request = null;
		this.#review = null;
	}

	async open(purpose: FinderPurpose) {
		const repository = this.view.repository();
		if (repository === null || !this.view.available(purpose)) return;
		if (untrack(() => this.#request) !== null) return;

		const request: FinderRequest = { repository, purpose, files: null };
		this.#review = this.view.review();
		this.#request = request;
		const isCurrent = () =>
			this.#request === request && this.#stillAsked(request);

		try {
			const files = await safeInvoke("list_tracked_files", {
				path: repository,
			});
			if (isCurrent()) this.#request = { ...request, files };
		} catch (error) {
			if (!isCurrent()) return;

			this.close();
			reportErrorToast(error, "Could not list this repository's files");
		}
	}

	#stillAsked({ repository, purpose }: FinderRequest): boolean {
		return (
			repository === this.view.repository() &&
			this.view.available(purpose) &&
			(purpose === "history" || this.#sameReview())
		);
	}

	#sameReview(): boolean {
		const opened = this.#review;
		if (opened === null) return true;

		const now = this.view.review();
		return (
			opened.activeReviewId === now?.activeReviewId &&
			opened.shownReviewId === now.shownReviewId
		);
	}
}
