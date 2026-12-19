import type { Attachment } from "svelte/attachments";
import { type SelectedCode, selectedCode } from "./code-copy.js";

/** Hands `onchange` the stretch of one row's code the page's selection holds
 *  in the surface, or undefined where it holds none, each time the selection
 *  settles: as the keys move it, or as the press that made it lifts. While a
 *  press is held the selection is still being made, so nothing is reported. */
export function codeSelections(
	onchange: (selected: SelectedCode | undefined) => void,
): Attachment<HTMLElement> {
	return (surface) => {
		const document = surface.ownerDocument;
		let pressed = false;

		function report() {
			const selection = document.getSelection();
			onchange(selection ? selectedCode(selection, surface) : undefined);
		}

		function press() {
			pressed = true;
		}

		function lift() {
			pressed = false;
			report();
		}

		function change() {
			if (!pressed) report();
		}

		document.addEventListener("pointerdown", press);
		document.addEventListener("pointerup", lift);
		document.addEventListener("selectionchange", change);
		return () => {
			document.removeEventListener("pointerdown", press);
			document.removeEventListener("pointerup", lift);
			document.removeEventListener("selectionchange", change);
		};
	};
}
