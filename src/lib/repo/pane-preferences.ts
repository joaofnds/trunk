import { preference } from "../settings/preferences.js";
import { savedBoolean, savedNumber } from "../settings/saved-values.js";

export const DEFAULT_SIDEBAR_WIDTH = 220;
export const DEFAULT_DETAIL_PANE_WIDTH = 280;

export const sidebarWidthPreference = preference("left_pane_width", (saved) =>
	savedNumber(saved, DEFAULT_SIDEBAR_WIDTH),
);
export const detailPaneWidthPreference = preference(
	"right_pane_width",
	(saved) => savedNumber(saved, DEFAULT_DETAIL_PANE_WIDTH),
);

export const sidebarCollapsedPreference = collapsed("left_pane_collapsed");
export const detailPaneCollapsedPreference = collapsed("right_pane_collapsed");
export const reviewSidebarCollapsedPreference = collapsed(
	"review_left_pane_collapsed",
);

function collapsed(key: string) {
	return preference(key, (saved) => savedBoolean(saved, { fallback: false }));
}
