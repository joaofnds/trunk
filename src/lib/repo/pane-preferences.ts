import { preference } from "../settings/preferences.js";
import { savedBoolean, savedNumber } from "../settings/saved-values.js";

export const DEFAULT_LEFT_PANE_WIDTH = 220;
export const DEFAULT_RIGHT_PANE_WIDTH = 280;

export const leftPaneWidthPreference = preference("left_pane_width", (saved) =>
	savedNumber(saved, DEFAULT_LEFT_PANE_WIDTH),
);
export const rightPaneWidthPreference = preference(
	"right_pane_width",
	(saved) => savedNumber(saved, DEFAULT_RIGHT_PANE_WIDTH),
);

export const leftPaneCollapsedPreference = collapsed("left_pane_collapsed");
export const rightPaneCollapsedPreference = collapsed("right_pane_collapsed");
export const reviewLeftPaneCollapsedPreference = collapsed(
	"review_left_pane_collapsed",
);

function collapsed(key: string) {
	return preference(key, (saved) => savedBoolean(saved, false));
}
