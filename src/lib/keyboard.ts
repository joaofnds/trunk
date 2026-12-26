/**
 * One reading of a keydown for every shortcut handler in the app.
 *
 * A chord is the held modifiers, in a fixed order, then the key: "j",
 * "Meta+j", "Meta+Shift+w", "Ctrl+Tab". Because the modifiers are part of the
 * chord, a handler bound to "j" cannot fire on Cmd+J, and a handler bound to
 * "Meta+j" cannot fire on a bare J. Single-character keys are lowercased so
 * Shift is carried by the modifier list rather than by the letter's case.
 * Symbols stay as the layout reports them, so Cmd+Shift+= arrives as
 * "Meta+Shift++" on a US layout.
 */
export function keyChord(e: KeyboardEvent): string {
	const held: string[] = [];
	if (e.metaKey) held.push("Meta");
	if (e.ctrlKey) held.push("Ctrl");
	if (e.altKey) held.push("Alt");
	if (e.shiftKey) held.push("Shift");

	if (isModifierName(e.key)) return held.join("+");

	return [...held, normalizeKey(e.key)].join("+");
}

/**
 * Whether an input method takes the key, as it takes Enter, Escape and the arrows
 * to choose and confirm the text it composes. WebKit can end the composition before
 * the Enter that confirms it arrives, which still carries the input method's key code.
 */
export function inputMethodTakes(event: KeyboardEvent): boolean {
	return event.isComposing || event.keyCode === 229;
}

const MODIFIER_NAMES = new Set(["Meta", "Control", "Alt", "Shift"]);

function isModifierName(key: string): boolean {
	return MODIFIER_NAMES.has(key);
}

function normalizeKey(key: string): string {
	return key.length === 1 ? key.toLowerCase() : key;
}

/** A background tab can keep an anchored dialog mounted while another tab owns the keyboard. */
export function keyInDialog(event?: KeyboardEvent): boolean {
	const target =
		event?.target instanceof Element ? event.target : document.activeElement;
	if (target?.closest('dialog[open], [role="dialog"]')) return true;

	return Array.from(document.querySelectorAll("dialog:modal")).some(
		(dialog) =>
			dialog.getClientRects().length > 0 &&
			getComputedStyle(dialog).visibility === "visible",
	);
}

export function focusInEditable(active: Element | null): boolean {
	if (!(active instanceof HTMLElement)) return false;

	if (
		active instanceof HTMLInputElement ||
		active instanceof HTMLTextAreaElement ||
		active instanceof HTMLSelectElement
	) {
		return true;
	}

	return (
		active.isContentEditable ||
		active.getAttribute("contenteditable") === "true"
	);
}

export function onMac(): boolean {
	return navigator.platform.startsWith("Mac");
}

/**
 * Whether the shortcut modifier is held: Cmd on macOS, where Ctrl+A, E, B, F,
 * K and the rest move and delete in a text field, and Ctrl or the system key
 * elsewhere.
 */
export function shortcutModifier(e: KeyboardEvent): boolean {
	if (onMac()) return e.metaKey;

	return e.ctrlKey || e.metaKey;
}

/** A shortcut's keys as this system's keyboard prints them, the modifier first. */
export function shortcutKeys(...keys: string[]): string[] {
	if (onMac()) return ["⌘", ...keys];

	return ["Ctrl", ...keys.map((key) => (key === "⇧" ? "Shift" : key))];
}

export function shortcutLabel(...keys: string[]): string {
	return shortcutKeys(...keys).join(onMac() ? "" : "+");
}

/** The same shortcut as `aria-keyshortcuts` spells it. */
export function ariaShortcut(keys: string): string {
	return `${onMac() ? "Meta" : "Control"}+${keys}`;
}
