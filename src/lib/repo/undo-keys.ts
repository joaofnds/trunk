import { onMount } from "svelte";
import { focusInEditable, keyChord, onMac } from "../keyboard.js";
import { isUpdateFrozen } from "../updates/updates-lifecycle.js";

interface UndoKeysView {
	undo(): Promise<void>;
	redo(): Promise<void>;
}

/** Runs the undo and redo keys until the component being initialised is gone. */
export function onUndoKeys(view: UndoKeysView): void {
	function press(event: KeyboardEvent) {
		const step = stepOf(keyChord(event));
		if (step === null || belongsElsewhere()) return;

		event.preventDefault();
		// A held key repeats, and each repeat would step one more commit.
		if (!event.repeat) void view[step]();
	}

	onMount(() => {
		window.addEventListener("keydown", press);
		return () => window.removeEventListener("keydown", press);
	});
}

/** Cmd is the shortcut key on macOS, where Ctrl+Z belongs to nothing, and Ctrl
 *  or the system key elsewhere. */
function stepOf(chord: string): "undo" | "redo" | null {
	const modifiers = onMac() ? ["Meta"] : ["Ctrl", "Meta"];
	if (modifiers.some((modifier) => chord === `${modifier}+z`)) return "undo";
	if (modifiers.some((modifier) => chord === `${modifier}+Shift+z`))
		return "redo";

	return null;
}

/** A focused field undoes its own typing, an open dialog is still asking the
 *  user something, and an update in preparation has frozen the app. */
function belongsElsewhere(): boolean {
	return (
		isUpdateFrozen() ||
		focusInEditable(document.activeElement) ||
		document.querySelector("dialog[open]") !== null
	);
}
