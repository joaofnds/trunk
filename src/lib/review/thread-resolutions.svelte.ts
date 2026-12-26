import { onDestroy } from "svelte";
import type {
	CommentResolution,
	OrphanReason,
	ReviewId,
	Thread,
} from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import type { ReviewComments } from "./review-comments.svelte.js";
import { threadLocation } from "./thread-location.js";

interface ThreadResolutionsView {
	comments(): ReviewComments;
	repoPath(): string;
	/** Finding the code reads a blob per thread, so a hidden panel waits. */
	visible(): boolean;
	onfailure(error: unknown): void;
}

interface Question {
	readonly reviewId: ReviewId | null;
	readonly revision: number;
}

const REASONS: Record<OrphanReason, string> = {
	CommitGone: "Commit gone",
	FileGone: "File gone",
	LineOutOfRange: "Line out of range",
	ContentGone: "Code gone",
	Unreadable: "Code unreadable",
};

export class ThreadResolutions {
	#all = $state.raw<readonly CommentResolution[]>([]);
	readonly #byId = $derived.by(
		() => new Map(this.#all.map((resolution) => [resolution.id, resolution])),
	);
	#asked: Question | null = null;
	#read = 0;
	#readingAll = false;
	#refsOwed = false;

	constructor(private readonly view: ThreadResolutionsView) {
		$effect(() => {
			if (view.visible()) this.#follow();
		});

		onDestroy(() => {
			this.#read++;
		});
	}

	/** Why a thread's code cannot be opened, or null while it can. */
	orphanReason(thread: Thread): string | null {
		const reason = this.#byId.get(thread.id)?.orphan_reason ?? null;

		return reason === null ? null : REASONS[reason];
	}

	isJumpable(thread: Thread): boolean {
		return (
			threadLocation(thread) !== null && this.orphanReason(thread) === null
		);
	}

	#follow(): void {
		const { revision, revisionScope } = this.view.comments();
		const reviewId = this.view.comments().shownReviewId;
		const before = this.#asked?.reviewId === reviewId ? this.#asked : null;
		if (before?.revision === revision) {
			if (this.#refsOwed) void this.#readRefs(reviewId);
			return;
		}

		// A gap can hold a full refresh even when the last one only moved refs.
		const onlyRefsMoved =
			before?.revision === revision - 1 && revisionScope === "refs";
		this.#asked = { reviewId, revision };
		if (onlyRefsMoved) {
			void this.#readRefs(reviewId);
			return;
		}

		this.#refsOwed = false;
		void this.#readAll(reviewId);
	}

	async #readAll(reviewId: ReviewId | null): Promise<void> {
		const read = ++this.#read;
		this.#readingAll = true;

		try {
			const all = await safeInvoke("resolve_threads", {
				path: this.view.repoPath(),
				reviewId,
			});
			if (read === this.#read) this.#all = all;
		} catch (error) {
			if (read !== this.#read) return;

			if (this.view.visible()) {
				this.view.onfailure(error);
			} else {
				this.#asked = null;
				this.#refsOwed = false;
			}
		} finally {
			if (read === this.#read) {
				this.#readingAll = false;
				this.#settleRefs(reviewId);
			}
		}
	}

	async #readRefs(reviewId: ReviewId | null): Promise<void> {
		this.#refsOwed = this.#readingAll;
		if (this.#readingAll) return;

		const read = ++this.#read;
		try {
			const moved = await safeInvoke("resolve_thread_refs", {
				path: this.view.repoPath(),
				reviewId,
			});
			if (read !== this.#read) return;

			const ids = new Set(moved.map(({ id }) => id));
			this.#all = [...this.#all.filter(({ id }) => !ids.has(id)), ...moved];
		} catch (error) {
			if (read !== this.#read) return;

			if (this.view.visible()) this.view.onfailure(error);
			else this.#refsOwed = true;
		}
	}

	#settleRefs(reviewId: ReviewId | null): void {
		const { shownReviewId, revision } = this.view.comments();
		const current =
			reviewId === shownReviewId && this.#asked?.revision === revision;
		if (this.#refsOwed && this.view.visible() && current) {
			void this.#readRefs(reviewId);
		}
	}
}
