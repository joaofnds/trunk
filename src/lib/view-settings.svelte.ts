import { contentModePreference } from "./diff/diff-mode-preferences.js";
import { DiffPreferences } from "./diff/diff-preferences.svelte.js";
import { columnVisibilityPreference } from "./graph/column-visibility.js";
import { loadFonts } from "./settings/font-settings.js";
import { LoadedPreference } from "./settings/loaded-preference.svelte.js";
import { preference } from "./settings/preferences.js";
import { savedBoolean } from "./settings/saved-values.js";
import { machineGroupingPreference } from "./tabs/machine-grouping.js";

const treeViewPreference = preference("tree_view_enabled", (saved) =>
	savedBoolean(saved, false),
);
const hiddenFoldersPreference = preference("picker_hidden_folders", (saved) =>
	savedBoolean(saved, false),
);

/** How the user has the window show things. No repository may be drawn before
 *  `loaded`: a diff drawn under the defaults picks the wrong view for a frame,
 *  and inline hunks over a full-file payload build every line of a large file
 *  at once. */
export class ViewSettings {
	readonly contentMode = new LoadedPreference(
		contentModePreference,
		"diff content mode",
	);
	readonly treeView = new LoadedPreference(
		treeViewPreference,
		"the file view setting",
	);
	readonly columnVisibility = new LoadedPreference(
		columnVisibilityPreference,
		"column visibility",
	);
	readonly hiddenFolders = new LoadedPreference(
		hiddenFoldersPreference,
		"the hidden folders setting",
	);
	readonly machineGrouping = new LoadedPreference(
		machineGroupingPreference,
		"the machine grouping setting",
	);
	#diff = $state.raw<DiffPreferences | null>(null);

	get loaded(): boolean {
		return this.#diff !== null;
	}

	/** Null until every setting is loaded. */
	get diff(): DiffPreferences | null {
		return this.#diff;
	}

	async load(): Promise<void> {
		const diff = DiffPreferences.load();
		await Promise.all([
			diff,
			loadFonts(),
			this.contentMode.load(),
			this.treeView.load(),
			this.columnVisibility.load(),
			this.hiddenFolders.load(),
			this.machineGrouping.load(),
		]);

		this.#diff = await diff;
	}
}
