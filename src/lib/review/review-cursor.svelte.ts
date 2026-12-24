import { tick } from "svelte";
import type { ReviewId, Thread, ThreadId } from "../command-replies.js";

interface ReviewCursorView {
	reviewId(): ReviewId | null;
	/** The threads on the page, from the top down. */
	threads(): readonly Thread[];
	/** The part of the panel that scrolls the threads. */
	body(): HTMLElement | undefined;
	/** Whether the panel is on screen and takes keys. */
	visible(): boolean;
}

interface Place {
	readonly reviewId: ReviewId | null;
	readonly id: ThreadId;
	/** Where the thread was among those shown. */
	readonly at: number;
}

/** The thread the keys act on. Once a filter hides it, the thread shown in its
 *  place takes over. */
export class ReviewCursor {
	#place = $state.raw<Place | null>(null);
	#fromKeys = $state(false);

	/** The place among the shown threads of the one it is on, or -1. */
	readonly #at: number = $derived.by(() => {
		const place = this.#place;
		if (place === null || place.reviewId !== this.view.reviewId()) return -1;

		const threads = this.view.threads();
		const found = threads.findIndex(({ id }) => id === place.id);
		return found === -1 ? Math.min(place.at, threads.length - 1) : found;
	});

	constructor(private readonly view: ReviewCursorView) {}

	/** The thread it is on, or null when none was chosen in this review. */
	get thread(): Thread | null {
		return this.view.threads()[this.#at] ?? null;
	}

	/** Whether to draw it. A pointer press already shows where it landed. */
	get drawn(): boolean {
		return this.#fromKeys;
	}

	/** The page's card for the thread it is on. */
	get card(): HTMLElement | null {
		const id = this.thread?.id;
		if (id === undefined) return null;

		const selector = `[data-thread-id="${CSS.escape(id)}"]`;
		return this.view.body()?.querySelector<HTMLElement>(selector) ?? null;
	}

	isOn(thread: Thread): boolean {
		return this.thread?.id === thread.id;
	}

	place(thread: Thread): void {
		this.#place = {
			reviewId: this.view.reviewId(),
			id: thread.id,
			at: this.view.threads().findIndex(({ id }) => id === thread.id),
		};
	}

	press(thread: Thread): void {
		this.place(thread);
		this.#fromKeys = false;
	}

	/** Moves to the next thread or the one before, taking the focus there. */
	step(direction: 1 | -1): void {
		const threads = this.view.threads();
		const last = threads.length - 1;
		const thread = threads[Math.max(0, Math.min(last, this.#at + direction))];
		if (!thread) return;

		this.place(thread);
		this.#fromKeys = true;
		this.card?.focus({ preventScroll: true });
		void tick().then(() => {
			if (this.view.visible() && this.isOn(thread))
				this.card?.scrollIntoView({ block: "nearest" });
		});
	}
}
