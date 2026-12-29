import type { NamedShortcut } from "../keyboard.js";
import type { FieldPath } from "./recent-picker-folder.js";
import type { PickerChoice } from "./recent-picker-items.js";

export type PickerAction =
	| { readonly kind: "highlight-down" }
	| { readonly kind: "highlight-up" }
	| { readonly kind: "pick" }
	| { readonly kind: "close" }
	| { readonly kind: "back" }
	| { readonly kind: "complete" }
	| { readonly kind: "toggle-hidden" }
	| { readonly kind: "ignore" };

export interface PickerKeyContext {
	readonly key: string;
	readonly queryEmpty: boolean;
	readonly command: boolean;
	readonly shift: boolean;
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

export function pickerKeyAction(context: PickerKeyContext): PickerKeyResult {
	switch (context.key) {
		case "ArrowDown":
			return { action: { kind: "highlight-down" }, preventDefault: true };
		case "ArrowUp":
			return { action: { kind: "highlight-up" }, preventDefault: true };
		case "Enter":
			return { action: { kind: "pick" }, preventDefault: true };
		case "Escape":
			return { action: { kind: "close" }, preventDefault: true };
		case "Backspace":
			return context.queryEmpty
				? { action: { kind: "back" }, preventDefault: false }
				: IGNORE;
		case "Tab":
			return context.completes && !context.shift
				? { action: { kind: "complete" }, preventDefault: true }
				: IGNORE;
		// Finder's shortcut for hidden files. Shift turns the period into ">"
		// on most layouts.
		case ".":
		case ">":
			return context.command && context.shift
				? { action: { kind: "toggle-hidden" }, preventDefault: true }
				: IGNORE;
		default:
			return IGNORE;
	}
}

export function completesTo(
	item: PickerChoice | undefined,
): item is Extract<PickerChoice, { kind: "entry" }> {
	return item?.kind === "entry";
}

export function folderShortcuts(
	highlighted: PickerChoice | undefined,
	field: FieldPath | null,
): NamedShortcut[] {
	const shortcuts: NamedShortcut[] = [{ keys: ["↑", "↓"], action: "Move" }];
	const returns = highlighted && returnAction(highlighted);
	if (returns) shortcuts.push({ keys: ["↵"], action: returns });
	if (completesTo(highlighted)) {
		shortcuts.push({ keys: ["⇥"], action: "Complete" });
	}
	if (highlighted?.kind !== "up" && deletesFolder(field)) {
		shortcuts.push({ keys: ["⌫"], action: "Up" });
	}
	shortcuts.push({ keys: ["esc"], action: "Close" });

	return shortcuts;
}

function deletesFolder(field: FieldPath | null): boolean {
	return field?.filter === "" && field.folder !== "~" && field.folder !== "/";
}

function returnAction(item: PickerChoice): string | null {
	switch (item.kind) {
		case "entry":
			return item.entry.repository ? "Open" : "Enter Folder";
		case "here":
			return "Open";
		case "up":
			return "Up";
		case "repository":
		case "mac":
		case "browse":
			return null;
	}
}

export function nextHighlightedIndex(
	direction: "up" | "down",
	{ current, length }: { readonly current: number; readonly length: number },
): number {
	if (length === 0) return 0;

	if (direction === "down") return Math.min(length - 1, current + 1);

	return Math.max(0, current - 1);
}

export function clampHighlightedIndex(
	index: number,
	{ length }: { readonly length: number },
): number {
	if (length === 0) return 0;

	if (index > length - 1) return length - 1;

	if (index < 0) return 0;

	return index;
}
