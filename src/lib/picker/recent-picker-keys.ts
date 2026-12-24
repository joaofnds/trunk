import type { FieldPath } from "./recent-picker-folder.js";
import type { PickerChoice } from "./recent-picker-items.js";

/**
 * Pure key/index logic for the recent-repos picker.
 *
 * Extracted so the keyboard contract (when Backspace goes back, which keys
 * preventDefault, what the arrow keys do at list edges) is unit-testable
 * without rendering the component.
 */

export type PickerAction =
	| { readonly kind: "highlight-down" }
	| { readonly kind: "highlight-up" }
	| { readonly kind: "pick" }
	| { readonly kind: "close" }
	/** Back from the view on show: out of a folder, a Mac, or the picker. */
	| { readonly kind: "back" }
	/** Complete the folder field to the highlighted subfolder. */
	| { readonly kind: "complete" }
	/** Show the hidden folders, or hide them again. */
	| { readonly kind: "toggle-hidden" }
	| { readonly kind: "ignore" };

export interface PickerKeyContext {
	readonly key: string;
	readonly queryEmpty: boolean;
	/** Whether an input method is composing the text the key belongs to. */
	readonly composing: boolean;
	readonly command: boolean;
	readonly shift: boolean;
	/** Whether Tab has a highlighted subfolder to complete the field to. */
	readonly completes: boolean;
}

const IGNORE: PickerKeyResult = {
	action: { kind: "ignore" },
	preventDefault: false,
};

interface PickerKeyResult {
	readonly action: PickerAction;
	readonly preventDefault: boolean;
}

export function pickerKeyAction(ctx: PickerKeyContext): PickerKeyResult {
	// An input method takes Enter, the arrows and Escape to choose and confirm
	// what it composes, so none of them reaches the list until it is done.
	if (ctx.composing) return IGNORE;

	switch (ctx.key) {
		case "ArrowDown":
			return { action: { kind: "highlight-down" }, preventDefault: true };
		case "ArrowUp":
			return { action: { kind: "highlight-up" }, preventDefault: true };
		case "Enter":
			return { action: { kind: "pick" }, preventDefault: true };
		case "Escape":
			return { action: { kind: "close" }, preventDefault: true };
		case "Backspace":
			// Back only when there's nothing to delete; otherwise let the
			// browser keep removing characters.
			return ctx.queryEmpty
				? { action: { kind: "back" }, preventDefault: false }
				: IGNORE;
		case "Tab":
			return ctx.completes && !ctx.shift
				? { action: { kind: "complete" }, preventDefault: true }
				: IGNORE;
		// Finder's shortcut for hidden files. Shift turns the period into ">"
		// on most layouts.
		case ".":
		case ">":
			return ctx.command && ctx.shift
				? { action: { kind: "toggle-hidden" }, preventDefault: true }
				: IGNORE;
		default:
			return IGNORE;
	}
}

/** Whether Tab completes the folder field to `item`, which it does only for a
 *  subfolder or repository of the folder listed. */
export function completesTo(
	item: PickerChoice | undefined,
): item is Extract<PickerChoice, { kind: "entry" }> {
	return item?.kind === "entry";
}

/** The keys the footer names while the picker browses a Mac's folders, with
 *  `highlighted` the item Return and Tab act on and `field` the path in the
 *  folder field, each as the keys pressed together and what they do. */
export function folderKeys(
	highlighted: PickerChoice | undefined,
	field: FieldPath | null,
): [string[], string][] {
	const keys: [string[], string][] = [[["↑", "↓"], "move"]];
	const returns = highlighted && returnMeaning(highlighted);
	if (returns) keys.push([["↵"], returns]);
	if (completesTo(highlighted)) keys.push([["⇥"], "complete"]);
	if (field?.filter === "" && field.folder !== "~" && field.folder !== "/") {
		keys.push([["⌫"], "up"]);
	}
	keys.push([["⌘", "⇧", "."], "hidden folders"], [["esc"], "close"]);

	return keys;
}

/** What Return does on `item` among a Mac's folders. */
function returnMeaning(item: PickerChoice): string | null {
	switch (item.kind) {
		case "entry":
			return item.entry.repository ? "open" : "enter folder";
		case "here":
			return "open";
		case "up":
			return "up";
		case "repository":
		case "mac":
		case "browse":
			return null;
	}
}

export function nextHighlightedIdx(
	direction: "up" | "down",
	{ current, length }: { readonly current: number; readonly length: number },
): number {
	if (length === 0) return 0;
	if (direction === "down") return Math.min(length - 1, current + 1);
	return Math.max(0, current - 1);
}

export function clampHighlightedIdx(
	idx: number,
	{ length }: { readonly length: number },
): number {
	if (length === 0) return 0;
	if (idx > length - 1) return length - 1;
	if (idx < 0) return 0;
	return idx;
}
