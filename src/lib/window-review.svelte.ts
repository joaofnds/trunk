import { onMount } from "svelte";
import { loadedPreference } from "./loaded-preference.svelte.js";
import { ALL_THREADS } from "./review-filter.js";
import { getReviewThreadsHidden, setReviewThreadsHidden } from "./store.js";
import { showToast } from "./toast.svelte.js";
import type { ThreadFilter } from "./types.js";

/** Whether the window is reviewing, and which review threads every tab shows.
 *  Construct during component initialisation. */
export class WindowReview {
	/** Whether the window is in review mode. Each repository keeps the review it
	 *  opened until the window leaves it. */
	open = $state(false);
	/** Whether the center shows the review itself and not one of its diffs, so
	 *  the toolbar's Review button returns to it instead of ending the review. */
	panelShowing = $state(true);
	threadFilter = $state.raw<ThreadFilter>(ALL_THREADS);
	readonly #threadsHidden = loadedPreference(false);

	constructor() {
		onMount(() =>
			this.#threadsHidden.load(getReviewThreadsHidden, () =>
				showToast("Could not load hidden review threads", "error"),
			),
		);
	}

	/** Whether the graph and the diffs leave review threads out. */
	get threadsHidden(): boolean {
		return this.#threadsHidden.value;
	}

	async hideThreads(hidden: boolean): Promise<void> {
		this.#threadsHidden.choose(hidden);
		try {
			await setReviewThreadsHidden(hidden);
		} catch {
			showToast("Could not save hidden review threads", "error");
		}
	}
}
