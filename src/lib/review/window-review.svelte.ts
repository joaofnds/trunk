import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import {
	type Preference,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { ALL_THREADS, type ThreadFilter } from "./review-filter.js";

const HIDDEN_KEY = "review_filter";

/** Whether review threads are hidden. The key once held which threads show,
 *  and every answer but "none" showed some. */
const threadsHiddenPreference: Preference<boolean> = {
	unsaved: false,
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

export class WindowReview {
	open = $state(false);
	#onScreen = $state.raw<TabReview | null>(null);
	threadFilter = $state.raw<ThreadFilter>(ALL_THREADS);
	readonly #threadsHidden = new LoadedPreference(
		threadsHiddenPreference,
		"hidden review threads",
	);

	load(): void {
		void this.#threadsHidden.load();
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

	get threadsHidden(): boolean {
		return this.#threadsHidden.value;
	}

	hideThreads(hidden: boolean): void {
		this.#threadsHidden.choose(hidden);
	}
}
