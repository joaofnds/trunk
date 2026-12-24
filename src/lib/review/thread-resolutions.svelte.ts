import { onDestroy } from "svelte";
import type {
	CommentResolution,
	OrphanReason,
	ReviewId,
	Thread,
} from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import type { ReviewComments } from "./review-comments.svelte.js";

interface ThreadResolutionsView {
	comments(): ReviewComments;
	repoPath(): string;
	/** Whether the panel is on screen. Finding the code reads a blob per
	 *  thread, so a hidden panel waits. */
	visible(): boolean;
	/** Hears that the code could not be looked for. */
	onfailure(error: unknown): void;
}

/** One answer to look for: a review as one refresh left it. */
interface Question {
	readonly reviewId: ReviewId | null;
	readonly revision: number;
}

const REASONS: Record<OrphanReason, string> = {
	CommitGone: "commit gone",
	FileGone: "file gone",
	LineOutOfRange: "line out of range",
	ContentGone: "code gone",
	Unreadable: "code unreadable",
};

/** Whether the code each thread of the shown review points at can still be
 *  found. Construct during component initialisation. */
export class ThreadResolutions {
	#all = $state.raw<readonly CommentResolution[]>([]);
	readonly #byId = $derived.by(
		() => new Map(this.#all.map((resolution) => [resolution.id, resolution])),
	);
	/** What was last asked, or null when it has to be asked again. */
	#asked: Question | null = null;
	/** Counts the reads, so a slow one never lands on top of a newer one. */
	#read = 0;
	#readingAll = false;
	/** Whether only the refs still have to be looked up again. */
	#refsOwed = false;

	constructor(private readonly view: ThreadResolutionsView) {
		$effect(() => {
			if (view.visible()) this.#follow();
		});

		onDestroy(() => {
			this.#read++;
		});
	}

	isOrphan(thread: Thread): boolean {
		return this.#byId.get(thread.id)?.resolvable === false;
	}

	/** Why the code of a thread cannot be found, or null when it can. */
	orphanLabel(thread: Thread): string | null {
		const reason = this.#byId.get(thread.id)?.reason ?? null;
		return this.isOrphan(thread) && reason !== null ? REASONS[reason] : null;
	}

	/** Whether there is code to jump to. A thread on lines has some, of a
	 *  commit or of a file as it stands. */
	isJumpable(thread: Thread): boolean {
		const onLines = thread.anchor !== null || thread.content_pin !== null;
		return onLines && !this.isOrphan(thread);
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
			if (this.view.visible()) this.view.onfailure(error);
			else {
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

	/** Reads the refs that moved while everything was being read, unless the
	 *  panel has since gone on to ask something else. */
	#settleRefs(reviewId: ReviewId | null): void {
		const { shownReviewId, revision } = this.view.comments();
		const current =
			reviewId === shownReviewId && this.#asked?.revision === revision;
		if (this.#refsOwed && this.view.visible() && current)
			void this.#readRefs(reviewId);
	}
}
