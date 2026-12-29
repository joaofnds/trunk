import type { Attachment } from "svelte/attachments";
import { CELL, rowOf } from "./code-surface.js";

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
