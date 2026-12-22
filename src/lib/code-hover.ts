import type { Attachment } from "svelte/attachments";
import { CELL, rowOf } from "./code-copy.js";
import { forgetKeys } from "./code-keys.js";

/** Hands `onpoint` the row and side of each line of code the pointer moves onto,
 *  once until it leaves that line or `hasLine` says the reader has no line, as
 *  once another file took the place of the one under the pointer. A move with a
 *  button held hands over nothing, so selecting text never points at a line. */
export function codeHovers(
	onpoint: (row: number, side: string) => void,
	hasLine: () => boolean,
): Attachment<HTMLElement> {
	return (surface) => {
		let under: string | null = null;
		let lastX = Number.NaN;
		let lastY = Number.NaN;

		function handle(e: MouseEvent) {
			// The code scrolling under a pointer that stays put sends a move with
			// the same coordinates, and the reader pointed at nothing new.
			const stayed = e.clientX === lastX && e.clientY === lastY;
			lastX = e.clientX;
			lastY = e.clientY;
			if (stayed || e.buttons !== 0 || !(e.target instanceof Element)) return;

			const cell = e.target.closest<HTMLElement>(CELL);
			const row = cell === null ? null : rowOf(cell);
			const side = cell?.dataset.codeLine ?? "";
			const key = row === null ? null : `${row} ${side}`;
			if (key === under && hasLine()) return;

			under = key;
			if (row === null) return;

			forgetKeys(surface);
			onpoint(row, side);
		}

		function leave() {
			under = null;
		}

		surface.addEventListener("mousemove", handle);
		surface.addEventListener("mouseleave", leave);
		return () => {
			surface.removeEventListener("mousemove", handle);
			surface.removeEventListener("mouseleave", leave);
		};
	};
}
