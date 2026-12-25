import { onMount } from "svelte";
import { focusInEditable, keyChord, onMac } from "../keyboard.js";
import { isUpdateFrozen } from "../update-freeze.js";

interface UndoKeysView {
	undo(): Promise<void>;
	redo(): Promise<void>;
}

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

function stepOf(chord: string): "undo" | "redo" | null {
	const modifiers = onMac() ? ["Meta"] : ["Ctrl", "Meta"];
	if (modifiers.some((modifier) => chord === `${modifier}+z`)) return "undo";

	if (modifiers.some((modifier) => chord === `${modifier}+Shift+z`)) {
		return "redo";
	}

	return null;
}

function belongsElsewhere(): boolean {
	return (
		isUpdateFrozen() ||
		focusInEditable(document.activeElement) ||
		document.querySelector("dialog[open]") !== null
	);
}
