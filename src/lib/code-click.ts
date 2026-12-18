import type { Attachment } from "svelte/attachments";
import { CELL, rowOf } from "./code-copy.js";

/** Hands `onclick` the row and side of the code a primary click lands in,
 *  when nothing is selected after it. A click that ends selecting text, or
 *  lands beside the code, is about something else. */
export function codeClicks(
	onclick: (row: number, side: string) => void,
): Attachment<HTMLElement> {
	return (surface) => {
		function handle(e: MouseEvent) {
			if (e.button !== 0 || !(e.target instanceof Element)) return;

			const cell = e.target.closest<HTMLElement>(CELL);
			const selection = surface.ownerDocument.getSelection();
			if (!cell || (selection !== null && !selection.isCollapsed)) return;

			onclick(rowOf(cell), cell.dataset.codeLine ?? "");
		}

		surface.addEventListener("click", handle);
		return () => surface.removeEventListener("click", handle);
	};
}
