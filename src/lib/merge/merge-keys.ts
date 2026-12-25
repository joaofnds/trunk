import { onMount } from "svelte";
import {
	focusInEditable,
	inputMethodTakes,
	keyInDialog,
	shortcutModifier,
} from "../keyboard.js";

interface MergeKeysView {
	/** Whether the editor is on screen with a file that can change. Visited
	 *  tabs stay mounted, so a hidden one would act on a file the user cannot
	 *  see. */
	active(): boolean;
	/** The editor on the page. */
	editor(): HTMLElement | undefined;
	save(): void;
	/** Whether there is a conflict that way to go to. */
	canStep(direction: 1 | -1): boolean;
	/** Goes to the next conflict or the one before. */
	step(direction: 1 | -1): void;
}

/** Runs the merge editor's own keys until the component being initialised is
 *  gone. */
export function onMergeKeys(view: MergeKeysView): void {
	function save(event: KeyboardEvent) {
		// A field outside the editor, or a dialog over it, keeps its own Return.
		const active = document.activeElement;
		const elsewhere =
			focusInEditable(active) && !view.editor()?.contains(active);
		if (elsewhere || keyInDialog(event)) return;

		event.preventDefault();
		if (!event.repeat) view.save();
	}

	function step(event: KeyboardEvent, direction: 1 | -1) {
		// AltGr types a bracket on some layouts, which it reports as Ctrl held.
		const chorded =
			event.metaKey || (event.ctrlKey && !event.getModifierState("AltGraph"));
		if (
			chorded ||
			focusInEditable(document.activeElement) ||
			keyInDialog(event) ||
			!view.canStep(direction)
		) {
			return;
		}

		event.preventDefault();
		view.step(direction);
	}

	function press(event: KeyboardEvent) {
		if (event.defaultPrevented || inputMethodTakes(event) || !view.active()) {
			return;
		}

		if (event.key === "Enter" && shortcutModifier(event)) save(event);
		else if (event.key === "]") step(event, 1);
		else if (event.key === "[") step(event, -1);
	}

	onMount(() => {
		window.addEventListener("keydown", press);
		return () => window.removeEventListener("keydown", press);
	});
}
