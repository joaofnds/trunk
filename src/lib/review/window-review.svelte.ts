import { onMount } from "svelte";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import {
	type Preference,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { showToast } from "../toast.svelte.js";
import type { ThreadFilter } from "../types.js";
import { ALL_THREADS } from "./review-filter.js";

const HIDDEN_KEY = "review_filter";

/** Whether review threads are hidden. The key once held which threads show,
 *  and every answer but "none" showed some. */
const threadsHiddenPreference: Preference<boolean> = {
	async read() {
		const saved = await readPreference(HIDDEN_KEY);
		return saved === "none";
	},
	save: (hidden) => savePreference(HIDDEN_KEY, hidden ? "none" : "all"),
};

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
	readonly #threadsHidden = new LoadedPreference(false);

	constructor() {
		onMount(() =>
			this.#threadsHidden.load(threadsHiddenPreference.read, () =>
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
			await threadsHiddenPreference.save(hidden);
		} catch {
			showToast("Could not save hidden review threads", "error");
		}
	}
}
