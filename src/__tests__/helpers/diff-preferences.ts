import {
	DiffPreferences,
	type DiffSettings,
} from "../../lib/diff/diff-preferences.svelte.js";

/** The default settings, save the ones a test names. */
export function preferencesWith(changed: Partial<DiffSettings>) {
	return new DiffPreferences({
		layoutMode: "inline",
		renderMode: "source",
		contextLines: 3,
		ignoreWhitespace: false,
		showInvisibles: false,
		wordWrap: false,
		lineCredit: true,
		blameDetections: {},
		...changed,
	});
}
