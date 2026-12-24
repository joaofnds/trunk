import { CELL, SURFACE } from "./code-copy.js";

/** Keeps a selection that starts in one side of a split surface on that side.
 *  A press names its side on the surface as `data-selecting-side`, which the
 *  stylesheet reads to take the other side's cells out of the selection, so
 *  it neither paints them nor lets the drag land in them. A shift press
 *  extends the selection it already has, and a secondary press keeps it for
 *  the context menu, as a control press does on macOS, so all three keep the
 *  lock. */
export function installSideLock(document: Document) {
	function press(event: PointerEvent) {
		if (event.button !== 0 || event.shiftKey || event.ctrlKey) return;

		for (const locked of document.querySelectorAll<HTMLElement>(
			"[data-selecting-side]",
		)) {
			delete locked.dataset.selectingSide;
		}

		const target = event.target instanceof Element ? event.target : null;
		const cell = target?.closest<HTMLElement>(CELL);
		const surface = cell?.closest<HTMLElement>(SURFACE);
		if (!cell || !surface) return;

		surface.dataset.selectingSide = cell.dataset.codeLine ?? "";
	}

	document.addEventListener("pointerdown", press, true);
	return () => document.removeEventListener("pointerdown", press, true);
}
