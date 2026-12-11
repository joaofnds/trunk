/**
 * Pure key/index logic for the recent-repos picker.
 *
 * Extracted so the keyboard contract (when Backspace goes back, which keys
 * preventDefault, what the arrow keys do at list edges) is unit-testable
 * without rendering the component.
 */

export type PickerAction =
	| { kind: "highlight-down" }
	| { kind: "highlight-up" }
	| { kind: "pick" }
	| { kind: "close" }
	/** Back from the view on show: out of a folder, a Mac, or the picker. */
	| { kind: "back" }
	/** Go into the highlighted folder. */
	| { kind: "into" }
	/** Show the hidden folders, or hide them again. */
	| { kind: "toggle-hidden" }
	| { kind: "ignore" };

export interface PickerKeyContext {
	key: string;
	queryEmpty: boolean;
	/** Whether an input method is composing the text the key belongs to. */
	composing: boolean;
	command: boolean;
	shift: boolean;
}

const IGNORE: PickerKeyResult = {
	action: { kind: "ignore" },
	preventDefault: false,
};

export interface PickerKeyResult {
	action: PickerAction;
	preventDefault: boolean;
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
		case "ArrowRight":
			return ctx.queryEmpty
				? { action: { kind: "into" }, preventDefault: false }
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

export function nextHighlightedIdx(
	direction: "up" | "down",
	current: number,
	length: number,
): number {
	if (length === 0) return 0;
	if (direction === "down") return Math.min(length - 1, current + 1);
	return Math.max(0, current - 1);
}

export function clampHighlightedIdx(idx: number, length: number): number {
	if (length === 0) return 0;
	if (idx > length - 1) return length - 1;
	if (idx < 0) return 0;
	return idx;
}
