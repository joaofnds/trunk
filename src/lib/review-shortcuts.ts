// Bare keys owned by the Review pane while focus is outside a text editor.
export const REVIEW_KEYS = {
	reply: "r",
	done: "d",
	dismissed: "x",
	open: "o",
} as const;

export type ReviewKey = (typeof REVIEW_KEYS)[keyof typeof REVIEW_KEYS];

/** Which thread the keys act on, seen from one card: this one, another one
 *  until this one is selected, or none, outside the review panel. */
export type KeysActOn = "this" | "another" | "none";

/** What a card's control says about its key. */
export function shortcutHint(
	label: string,
	shortcut: ReviewKey,
	on: KeysActOn,
) {
	if (on === "none") return undefined;

	const key = shortcut.toUpperCase();
	return on === "this"
		? { title: `${label} (${key})`, "aria-keyshortcuts": key }
		: { title: `${label} (select this thread to use ${key})` };
}
