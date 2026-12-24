import { SvelteMap } from "svelte/reactivity";
import type { Thread, ThreadId } from "../command-replies.js";
import { isSettled } from "./review-filter.js";

interface Toggle {
	readonly changeCount: number;
	readonly collapsed: boolean;
}

/** A reader's toggle holds only until the thread's state next moves, so
 *  marking a thread done always folds it. */
export class ThreadFolds {
	readonly #toggles = new SvelteMap<ThreadId, Toggle>();

	isCollapsed(thread: Thread): boolean {
		const toggle = this.#toggles.get(thread.id);
		if (toggle?.changeCount === thread.history.length) return toggle.collapsed;

		return isSettled(thread.state);
	}

	toggle(thread: Thread) {
		this.#hold(thread, !this.isCollapsed(thread));
	}

	open(thread: Thread) {
		this.#hold(thread, false);
	}

	#hold(thread: Thread, collapsed: boolean) {
		this.#toggles.set(thread.id, {
			changeCount: thread.history.length,
			collapsed,
		});
	}
}
