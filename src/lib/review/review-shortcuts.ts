export const REVIEW_KEYS = {
	reply: "r",
	done: "d",
	dismissed: "x",
	open: "o",
} as const;

export type ReviewKey = (typeof REVIEW_KEYS)[keyof typeof REVIEW_KEYS];

export type KeysActOn = "this" | "another" | "none";

export function shortcutHint(
	label: string,
	shortcut: ReviewKey,
	on: KeysActOn,
) {
	if (on === "none") return undefined;

	const key = shortcut.toUpperCase();

	return on === "this"
		? { tooltip: `${label} (${key})`, "aria-keyshortcuts": key }
		: { tooltip: `${label} (select this thread to use ${key})` };
}
