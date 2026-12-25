import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import {
	type Preference,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { showToast } from "../toast.svelte.js";
import { ALL_THREADS, type ThreadFilter } from "./review-filter.js";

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

export interface TabReview {
	readonly showsPanel: boolean;
	showPanel(): void;
}

/** Whether the window is reviewing, and which review threads every tab shows. */
export class WindowReview {
	/** Whether the window is in review mode. Each repository keeps the review it
	 *  opened until the window leaves it. */
	open = $state(false);
	#onScreen = $state.raw<TabReview | null>(null);
	threadFilter = $state.raw<ThreadFilter>(ALL_THREADS);
	readonly #threadsHidden = new LoadedPreference(false);

	load(): void {
		this.#threadsHidden.load(threadsHiddenPreference.read, () =>
			showToast("Could not load hidden review threads", "error"),
		);
	}

	get panelShowing(): boolean {
		return this.open && (this.#onScreen?.showsPanel ?? true);
	}

	follow(review: TabReview): () => void {
		this.#onScreen = review;

		return () => {
			if (this.#onScreen === review) this.#onScreen = null;
		};
	}

	press(): void {
		if (this.open && !this.panelShowing) this.#onScreen?.showPanel();
		else this.open = !this.open;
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
