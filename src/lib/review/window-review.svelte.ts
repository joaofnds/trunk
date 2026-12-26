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
	readonly onScreen: boolean;
	readonly showsPanel: boolean;
	showPanel(): void;
	/** Before the reader opens the review over this tab. */
	opening(): void;
	/** After the review closed from outside this tab. */
	closed(): void;
}

export class WindowReview {
	#open = $state(false);
	#tabs = $state.raw<readonly TabReview[]>([]);
	readonly #onScreen = $derived(this.#tabs.find((tab) => tab.onScreen));
	threadFilter = $state.raw<ThreadFilter>(ALL_THREADS);
	readonly #threadsHidden = new LoadedPreference(
		threadsHiddenPreference,
		"hidden review threads",
	);

	load(): void {
		void this.#threadsHidden.load();
	}

	get open(): boolean {
		return this.#open;
	}

	get panelShowing(): boolean {
		return this.open && (this.#onScreen?.showsPanel ?? true);
	}

	join(tab: TabReview): () => void {
		this.#tabs = [...this.#tabs, tab];

		return () => {
			this.#tabs = this.#tabs.filter((other) => other !== tab);
		};
	}

	press(): void {
		if (this.open && !this.panelShowing) {
			this.#onScreen?.showPanel();
			return;
		}

		if (!this.open) this.#onScreen?.opening();
		this.show(!this.open);
	}

	show(open: boolean, by?: TabReview): void {
		if (open === this.open) return;

		this.#open = open;
		for (const tab of this.#tabs) {
			if (open) tab.showPanel();
			else if (tab !== by) tab.closed();
		}
	}

	get threadsHidden(): boolean {
		return this.#threadsHidden.value;
	}

	hideThreads(hidden: boolean): void {
		this.#threadsHidden.choose(hidden);
	}
}
