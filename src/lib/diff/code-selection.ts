import { CELL, type CodeSide, SURFACE } from "./code-surface.js";

const HOLDER = "[data-selecting-side]";
/** Text a selection can reach outside code. */
const PROSE = "[data-prose]";

/** The code a selection can reach, undefined while it can reach only prose. */
export function selectableCode(document: Document): CodeSide | undefined {
	const surface = document.querySelector<HTMLElement>(HOLDER);
	if (!surface) return;

	return { surface, side: surface.dataset.selectingSide ?? "" };
}

/** Keeps a selection in the code or the prose it starts in, since code drawn on
 *  the page differs from its source: whitespace shows as glyphs, a line ends in
 *  a mark, and only the rows in view are there. A press names its side on the
 *  surface as `data-selecting-side`, which the stylesheet reads to leave that
 *  side's cells the only text that can be selected, and a press in prose takes
 *  the name away, which leaves only prose. A press on a control changes nothing,
 *  since the page keeps its selection. A shift press extends the selection it
 *  already has, and a secondary press in code keeps it for the context menu, as
 *  a control press does on macOS, so neither moves it to the other side. */
export function installCodeSelection(document: Document) {
	function press(event: PointerEvent) {
		const target = event.target instanceof Element ? event.target : null;
		const cell = target?.closest<HTMLElement>(CELL);
		if (!cell && !target?.closest(PROSE)) return;

		const held = selectableCode(document);
		const opensMenu = event.button !== 0 || event.ctrlKey;
		if (event.shiftKey || (opensMenu && cell && held)) return;

		if (held) delete held.surface.dataset.selectingSide;

		const surface = cell?.closest<HTMLElement>(SURFACE);
		if (surface) surface.dataset.selectingSide = cell?.dataset.codeLine ?? "";
	}

	document.addEventListener("pointerdown", press, true);
	return () => document.removeEventListener("pointerdown", press, true);
}
