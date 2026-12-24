import { untrack } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import type { ReplyId, Thread, ThreadId } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import type { ReviewVisibility } from "./review-visibility.svelte.js";
import { isUnread, unseenAgentReplies } from "./unread.js";

interface UnreadRepliesView {
	repoPath(): string;
	/** Every thread of the review on show. */
	threads(): readonly Thread[];
	/** The threads on the page, unfolded and let through by the filters. */
	shown(): readonly Thread[];
	/** What of the page is inside the viewport. */
	readonly visibility: ReviewVisibility;
	/** Whether the user can be looking at the page. */
	watched(): boolean;
}

/** Which threads hold a reply from the agent that the user has not seen, which
 *  only showing the reply clears. Construct during component
 *  initialisation. */
export class UnreadReplies {
	/** Every reply asked to be marked, so one that scrolls out and back before
	 *  the store's refresh is not asked for twice. */
	readonly #asked = new Set<ReplyId>();
	/** The threads that keep their marker while they stay on screen, or it
	 *  would vanish as the reader reached it. */
	readonly #held = new SvelteSet<ThreadId>();
	/** What the last mark was refused for. A refusal is a condition, so it is
	 *  announced when it starts and not once per refresh. */
	#failure: string | null = null;

	readonly #unread: ReadonlySet<ThreadId> = $derived.by(
		() =>
			new Set(
				this.view
					.threads()
					.filter(isUnread)
					.map(({ id }) => id),
			),
	);

	constructor(private readonly view: UnreadRepliesView) {
		$effect(() => this.#markSeen());
		$effect(() => this.#holdMarkers());
	}

	/** How many threads are unread, filtered or folded away included. */
	get count(): number {
		return this.#unread.size;
	}

	/** Whether a thread carries the unread marker. */
	marks(thread: Thread): boolean {
		return this.#unread.has(thread.id) || this.#held.has(thread.id);
	}

	#markSeen(): void {
		if (!this.view.watched()) return;

		const { replies } = this.view.visibility;
		const ids = this.view
			.shown()
			.flatMap(unseenAgentReplies)
			.map(({ id }) => id)
			.filter((id) => replies.has(id) && !this.#asked.has(id));
		if (ids.length === 0) return;

		for (const id of ids) this.#asked.add(id);
		void this.#mark(ids);
	}

	async #mark(ids: readonly ReplyId[]): Promise<void> {
		try {
			await safeInvoke("mark_replies_seen", {
				path: this.view.repoPath(),
				ids,
			});
			this.#failure = null;
		} catch (error) {
			// The next change that brings them into view asks again.
			for (const id of ids) this.#asked.delete(id);

			const failure = errorMessage(
				error,
				"Could not mark the shown replies read",
			);
			if (failure === this.#failure) return;

			this.#failure = failure;
			showToast(failure, "error");
		}
	}

	#holdMarkers(): void {
		const watched = this.view.watched();
		const shown = new Set(this.view.shown().map(({ id }) => id));
		for (const { id } of this.view.threads()) {
			const onScreen =
				watched && shown.has(id) && this.view.visibility.cards.has(id);
			const unread = this.#unread.has(id);
			untrack(() => {
				if (!onScreen) this.#held.delete(id);
				else if (unread) this.#held.add(id);
			});
		}
	}
}
