import { onMount } from "svelte";
import { focusInEditable, keyChord } from "../keyboard.js";

interface DiffKeysView {
	/** Visited tabs stay mounted, so a hidden one would act on a diff the user
	 *  cannot see. */
	active(): boolean;
	/** False when there is nothing to let go of. */
	letGo(): boolean;
	/** False when the selected lines take no comment. */
	comment(): boolean;
	step(direction: 1 | -1): void;
}

export function onDiffKeys(view: DiffKeysView): void {
	const listens = () =>
		view.active() && !focusInEditable(document.activeElement);

	// On the document, Escape comes after a menu that claims it on the window
	// first and before the host's own on the window, which closes the diff
	// unless the event arrives already handled.
	function release(event: KeyboardEvent) {
		if (event.defaultPrevented || keyChord(event) !== "Escape") return;

		if (listens() && view.letGo()) event.preventDefault();
	}

	function press(event: KeyboardEvent) {
		if (!listens()) return;

		const chord = keyChord(event);
		if (chord === "c" && view.comment()) {
			event.preventDefault();
		} else if (chord === "]" || chord === "[") {
			event.preventDefault();
			view.step(chord === "]" ? 1 : -1);
		}
	}

	onMount(() => {
		document.addEventListener("keydown", release);
		window.addEventListener("keydown", press);

		return () => {
			document.removeEventListener("keydown", release);
			window.removeEventListener("keydown", press);
		};
	});
}
