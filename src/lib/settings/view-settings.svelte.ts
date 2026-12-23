import { onMount } from "svelte";
import { contentModePreference } from "../diff/diff-mode-preferences.js";
import { DiffPreferences } from "../diff/diff-preferences.svelte.js";
import { showToast } from "../toast.svelte.js";
import type { ContentMode } from "../types.js";
import { loadFonts } from "./font-settings.js";

/**
 * The settings a repository's diffs are read and drawn under, the same in
 * every tab. Construct during component initialisation.
 *
 * No repository may be drawn before `loaded`: a diff drawn under the defaults
 * picks the wrong view for a frame, and inline hunks over a full-file payload
 * build every line of a large file at once. The fonts are among them, since a
 * graph and a diff drawn in the defaults are measured and laid out twice.
 */
export class ViewSettings {
	#contentMode = $state<ContentMode>("hunk");
	#contentModeChosen = false;
	#contentModeLoaded = $state(false);
	#fontsLoaded = $state(false);
	#diff = $state.raw<DiffPreferences | null>(null);

	constructor() {
		onMount(() => {
			void this.#loadContentMode();
			void DiffPreferences.load().then((preferences) => {
				this.#diff = preferences;
			});
			void loadFonts().then(() => {
				this.#fontsLoaded = true;
			});
		});
	}

	get loaded(): boolean {
		return this.#contentModeLoaded && this.#diff !== null && this.#fontsLoaded;
	}

	/** How diffs are drawn, or null until that is read. */
	get diff(): DiffPreferences | null {
		return this.#diff;
	}

	get contentMode(): ContentMode {
		return this.#contentMode;
	}

	async changeContentMode(mode: ContentMode): Promise<void> {
		this.#contentModeChosen = true;
		this.#contentMode = mode;
		try {
			await contentModePreference.save(mode);
		} catch {
			showToast("Could not save diff content mode", "error");
		}
	}

	async #loadContentMode(): Promise<void> {
		try {
			const saved = await contentModePreference.read();
			if (!this.#contentModeChosen) this.#contentMode = saved;
		} catch {
			showToast("Could not load diff content mode", "error");
		} finally {
			this.#contentModeLoaded = true;
		}
	}
}
