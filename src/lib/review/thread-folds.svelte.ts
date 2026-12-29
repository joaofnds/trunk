import { SvelteMap } from "svelte/reactivity";
import type { Thread, ThreadId } from "../command-replies.js";
import { isSettled } from "./review-filter.js";

interface Toggle {
	readonly changeCount: number;
	readonly collapsed: boolean;
}

export class ThreadFolds {
	readonly #toggles = new SvelteMap<ThreadId, Toggle>();

	isCollapsed(thread: Thread): boolean {
		const toggle = this.#toggles.get(thread.id);
		if (toggle?.changeCount === thread.history.length) return toggle.collapsed;

		return isSettled(thread.state);
	}

	toggle(thread: Thread) {
		this.#hold(thread, { collapsed: !this.isCollapsed(thread) });
	}

	open(thread: Thread) {
		this.#hold(thread, { collapsed: false });
	}

	#hold(thread: Thread, { collapsed }: Pick<Toggle, "collapsed">) {
		this.#toggles.set(thread.id, {
			changeCount: thread.history.length,
			collapsed,
		});
	}
}
