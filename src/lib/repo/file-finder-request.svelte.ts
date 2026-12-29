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
	readonly files: readonly TrackedFile[] | null;
}

interface FinderView {
	readonly repository: () => string | null;
	readonly available: (purpose: FinderPurpose) => boolean;
	readonly review: () => FinderReview | null;
}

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
