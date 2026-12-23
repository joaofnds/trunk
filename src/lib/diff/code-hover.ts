import type { Attachment } from "svelte/attachments";
import { CELL, rowOf } from "./code-copy.js";
import { forgetKeys } from "./code-keys.js";

interface Point {
	readonly x: number;
	readonly y: number;
}

/** How far apart the points tried along the pointer's way are, which has to be
 *  shorter than a line is tall or a line between two of them goes unseen. */
const TRIED_EVERY = 8;

/** The line of code in `surface` that a pointer going straight from `from` to
 *  `to` was over last. */
function lastCrossed(
	surface: HTMLElement,
	from: Point,
	to: Point,
): HTMLElement | null {
	const across = to.x - from.x;
	const down = to.y - from.y;
	const tries = Math.ceil(Math.hypot(across, down) / TRIED_EVERY);

	for (let step = tries - 1; step >= 0; step--) {
		const part = step / tries;
		const cell = document
			.elementFromPoint(from.x + across * part, from.y + down * part)
			?.closest<HTMLElement>(CELL);
		if (cell && surface.contains(cell)) return cell;
	}

	return null;
}

/** Hands `onpoint` the row and side of each line of code the pointer moves onto,
 *  once until it leaves that line or `hasLine` says the reader has no line, as
 *  once another file took the place of the one under the pointer. The browser
 *  tells of a fast pointer only every few lines, so one that moved off the code
 *  hands over the last line it crossed on the way. A move with a button held
 *  hands over nothing, so selecting text never points at a line. */
export function codeHovers(
	onpoint: (row: number, side: string) => void,
	hasLine: () => boolean,
): Attachment<HTMLElement> {
	return (surface) => {
		let under: string | null = null;
		let last: Point | null = null;
		let inside = false;

		function pointAt(cell: HTMLElement) {
			const row = rowOf(cell);
			const side = cell.dataset.codeLine ?? "";
			const key = `${row} ${side}`;
			if (key === under && hasLine()) return;

			under = key;
			forgetKeys(surface);
			onpoint(row, side);
		}

		/** Points at the line a pointer now off the code crossed last. */
		function pointBehind(e: MouseEvent, from: Point | null) {
			if (from === null || e.buttons !== 0) return;

			const crossed = lastCrossed(surface, from, pointOf(e));
			if (crossed !== null) pointAt(crossed);
		}

		function handle(e: MouseEvent) {
			// The code scrolling under a pointer that stays put sends a move with
			// the same coordinates, and the reader pointed at nothing new.
			const stayed = e.clientX === last?.x && e.clientY === last.y;
			const from = inside ? last : null;
			last = pointOf(e);
			inside = true;
			if (stayed || e.buttons !== 0 || !(e.target instanceof Element)) return;

			const cell = e.target.closest<HTMLElement>(CELL);
			if (cell !== null) {
				pointAt(cell);
				return;
			}

			pointBehind(e, from);
			under = null;
		}

		function leave(e: MouseEvent) {
			pointBehind(e, inside ? last : null);
			under = null;
			inside = false;
		}

		surface.addEventListener("mousemove", handle);
		surface.addEventListener("mouseleave", leave);
		return () => {
			surface.removeEventListener("mousemove", handle);
			surface.removeEventListener("mouseleave", leave);
		};
	};
}

function pointOf(e: MouseEvent): Point {
	return { x: e.clientX, y: e.clientY };
}
