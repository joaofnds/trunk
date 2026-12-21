import type { Attachment } from "svelte/attachments";
import { CELL, rowOf } from "./code-copy.js";
import { forgetKeys } from "./code-keys.js";
import type { Scheduler } from "./scheduler.js";

/** How long the pointer rests on a line before it counts as pointing at it. A
 *  pointer crossing the code on its way elsewhere stays on no line that long,
 *  and a tenth of a second still reads as an answer to the move. */
export const POINTER_REST_MS = 100;

/** Hands `onpoint` the row and side of the code the pointer rests on. Moving
 *  along one line keeps the count, and leaving the code, moving beside it or
 *  pressing a button ends it, so selecting text never points at a line. */
export function codeHovers(
	onpoint: (row: number, side: string) => void,
	scheduler: Scheduler,
): Attachment<HTMLElement> {
	return (surface) => {
		let under: string | null = null;
		let pending: number | null = null;
		let lastX = Number.NaN;
		let lastY = Number.NaN;

		function cancel() {
			if (pending !== null) scheduler.clearTimeout(pending);
			pending = null;
		}

		function point(row: number, side: string) {
			pending = null;
			forgetKeys(surface);
			onpoint(row, side);
		}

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
			if (key === under) return;

			under = key;
			cancel();
			if (row !== null)
				pending = scheduler.setTimeout(() => point(row, side), POINTER_REST_MS);
		}

		function leave() {
			under = null;
			cancel();
		}

		surface.addEventListener("mousemove", handle);
		surface.addEventListener("mouseleave", leave);
		surface.addEventListener("mousedown", cancel);
		return () => {
			surface.removeEventListener("mousemove", handle);
			surface.removeEventListener("mouseleave", leave);
			surface.removeEventListener("mousedown", cancel);
			cancel();
		};
	};
}
