import type { ContentMode, LayoutMode } from "../files/diff-modes.js";
import {
	type Preference,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { savedOption } from "../settings/saved-values.js";

export const contentModePreference = diffMode<ContentMode>(
	"diff_content_mode",
	["hunk", "full"],
	"hunk",
);

export const layoutModePreference = diffMode<LayoutMode>(
	"diff_layout_mode",
	["inline", "split"],
	"inline",
);

/** One of the two modes that a single setting held before they were apart. */
function diffMode<T extends string>(
	key: string,
	modes: readonly T[],
	fallback: T,
): Preference<T> {
	return {
		defaultValue: fallback,
		async read() {
			const saved = await readPreference(key);
			const option = savedOption(saved, modes);
			if (option) return option;

			const together = await readPreference("diff_view_mode");

			return savedOption(together, modes) ?? fallback;
		},
		save: (mode) => savePreference(key, mode),
	};
}
