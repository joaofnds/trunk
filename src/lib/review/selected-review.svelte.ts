import type { SessionCommit, Thread } from "../command-replies.js";
import { NewestReadSlots } from "../newest-read-slots.js";
import {
	type ReadFailure,
	type ReviewDetails,
	readReviewDetails,
} from "./review-store-read.js";

type SelectedReviewRead =
	| { readonly reviewId: string; readonly readState: "pending" | "failed" }
	| {
			readonly reviewId: string;
			readonly readState: "ready";
			readonly threads: Thread[];
			readonly commits: SessionCommit[];
	  };

/** Which read of a selected review is the latest, compared by identity because
 *  the user can leave a review and come back to it while a read is out. */
export interface SelectedReviewRequest {
	readonly reviewId: string;
}

/** The threads and commits of the review the user picked to look at, read apart
 *  from the active review's. */
export class SelectedReview {
	#read = $state.raw<SelectedReviewRead | null>(null);
	#failure = $state.raw<ReadFailure | null>(null);
	#latest: SelectedReviewRequest | null = null;
	readonly #slots = new NewestReadSlots();

	constructor(private readonly repoPath: string) {}

	get read(): SelectedReviewRead | null {
		return this.#read;
	}

	get failure(): ReadFailure | null {
		return this.#failure;
	}

	get latestRequest(): SelectedReviewRequest | null {
		return this.#latest;
	}

	/** Reads the review, keeping what is shown until the answer replaces it. */
	async load(reviewId: string): Promise<void> {
		const request = { reviewId };
		this.#latest = request;
		if (this.#read?.readState !== "ready")
			this.#read = { reviewId, readState: "pending" };
		if (!this.#slots.tryEnter() && !(await this.#slots.waitForTurn())) return;

		try {
			if (request !== this.#latest) return;

			const details = await readReviewDetails(this.repoPath, reviewId);
			if (request === this.#latest) this.#show(reviewId, details);
		} finally {
			this.#slots.leave();
		}
	}

	/** A failed read shows as pending while the reads behind it run again. */
	retry(): void {
		if (this.#read?.readState !== "failed") return;

		this.#read = { reviewId: this.#read.reviewId, readState: "pending" };
	}

	fail(reviewId: string, failure: ReadFailure | null): void {
		this.#latest = null;
		this.#read = { reviewId, readState: "failed" };
		this.#failure = failure;
	}

	/** Drops what was read, and every answer still on its way. */
	clear(): void {
		this.#latest = null;
		this.#read = null;
		this.#failure = null;
		this.#slots.turnAwayWaiting();
	}

	#show(reviewId: string, details: ReviewDetails): void {
		if ("failure" in details) {
			this.#failure = details.failure;
			this.#read = { reviewId, readState: "failed" };
			return;
		}

		this.#failure = null;
		this.#read = { reviewId, readState: "ready", ...details };
	}
}
