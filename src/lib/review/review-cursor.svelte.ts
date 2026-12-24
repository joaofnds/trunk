import { tick } from "svelte";
import type { ReviewId, Thread, ThreadId } from "../command-replies.js";

interface ReviewCursorView {
	reviewId(): ReviewId | null;
	threads(): readonly Thread[];
	body(): HTMLElement | undefined;
	visible(): boolean;
}

interface Place {
	readonly reviewId: ReviewId | null;
	readonly id: ThreadId;
	readonly at: number;
}

/** Once a filter hides the thread, the one shown in its place takes over. */
export class ReviewCursor {
	#place = $state.raw<Place | null>(null);
	#fromKeys = $state(false);

	readonly #at: number = $derived.by(() => {
		const place = this.#place;
		if (place === null || place.reviewId !== this.view.reviewId()) return -1;

		const threads = this.view.threads();
		const found = threads.findIndex(({ id }) => id === place.id);
		return found === -1 ? Math.min(place.at, threads.length - 1) : found;
	});

	constructor(private readonly view: ReviewCursorView) {}

	get thread(): Thread | null {
		return this.view.threads()[this.#at] ?? null;
	}

	/** A pointer press already shows where it landed. */
	get drawn(): boolean {
		return this.#fromKeys;
	}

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

	step(direction: 1 | -1): void {
		const threads = this.view.threads();
		const last = threads.length - 1;
		const thread = threads[Math.max(0, Math.min(last, this.#at + direction))];
		if (!thread) return;

		this.place(thread);
		this.#fromKeys = true;
		this.card?.focus({ preventScroll: true });
		void tick().then(() => {
			if (this.view.visible() && this.isOn(thread)) {
				this.card?.scrollIntoView({ block: "nearest" });
			}
		});
	}
}
