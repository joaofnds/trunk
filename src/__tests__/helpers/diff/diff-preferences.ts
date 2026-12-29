import { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import type { LayoutMode, RenderMode } from "../../../lib/files/diff-modes.js";
import type { LoadedPreference } from "../../../lib/settings/loaded-preference.svelte.js";

export interface DiffSettings {
	readonly layoutMode: LayoutMode;
	readonly renderMode: RenderMode;
	readonly contextLines: number;
	readonly ignoreWhitespace: boolean;
	readonly showInvisibles: boolean;
	readonly wordWrap: boolean;
	readonly lineCredit: boolean;
}

export function preferencesWith(
	chosen: Partial<DiffSettings>,
): DiffPreferences {
	const preferences = new DiffPreferences();
	show(preferences.layoutMode, chosen.layoutMode);
	show(preferences.renderMode, chosen.renderMode);
	show(preferences.contextLines, chosen.contextLines);
	show(preferences.ignoreWhitespace, chosen.ignoreWhitespace);
	show(preferences.showInvisibles, chosen.showInvisibles);
	show(preferences.wordWrap, chosen.wordWrap);
	show(preferences.lineCredit, chosen.lineCredit);

	return preferences;
}

function show<T>(setting: LoadedPreference<T>, value: T | undefined): void {
	if (value !== undefined) setting.changeWithoutSaving(() => value);
}

export function settingsOf(preferences: DiffPreferences): DiffSettings {
	return {
		layoutMode: preferences.layoutMode.value,
		renderMode: preferences.renderMode.value,
		contextLines: preferences.contextLines.value,
		ignoreWhitespace: preferences.ignoreWhitespace.value,
		showInvisibles: preferences.showInvisibles.value,
		wordWrap: preferences.wordWrap.value,
		lineCredit: preferences.lineCredit.value,
	};
}
