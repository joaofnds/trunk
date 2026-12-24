import type { ThreadId } from "../command-replies.js";
import type { ThreadReadingPosition } from "../review/diff-thread-position.js";
import type { HunkLine, ReadingLine, ThreadStart } from "./diff-row-lookup.js";
import type { DiffRow } from "./diff-rows.js";

/** The row a jump targets is usually not mounted when the jump happens, so
 *  navigation goes through row indices rather than `scrollIntoView` on a
 *  bound node. */
export interface DiffNav {
	searchRows(): readonly DiffRow[];
	revealSearchRow(row: number, onrevealed?: (mark: HTMLElement) => void): void;
	isReady(): boolean;
	ordinalOf(path: string, hunkIndex: number): number;
	scrollToHunk(ordinal: number): void;
	scrollToLine(line: HunkLine): void;
	scrollToThread(start: ThreadStart): boolean;
	scrollToRangeThread(threadId: ThreadId): boolean;
	step(direction: 1 | -1): void;
	position(): StopPosition | null;
	readingLine(): ReadingLine | null;
	readingThread(): ThreadReadingPosition | null;
}

export interface StopPosition {
	readonly current: number;
	readonly total: number;
	readonly previous: number;
	readonly next: number;
}

export interface StopJump {
	readonly ordinal: number;
	readonly top: number;
}

/** It steps on from the last jump while the top is still the row that jump
 *  left there, since near the end the list cannot scroll a stop up to the
 *  top, and the top alone would pick the same stop again. */
export function adjacentStop(
	stops: readonly number[],
	top: number,
	direction: 1 | -1,
	last: StopJump | null,
): number {
	const position = stopPosition(stops, top, last);
	return direction === 1 ? position.next : position.previous;
}

export function stopPosition(
	stops: readonly number[],
	top: number,
	last: StopJump | null,
): StopPosition {
	const total = stops.length;
	if (last !== null && last.top === top && last.ordinal < total) {
		const current = last.ordinal + 1;
		return {
			current,
			total,
			previous: last.ordinal - 1,
			next: current < total ? current : -1,
		};
	}

	// Scrolling updates the toolbar every frame, even on a file with thousands of stops.
	let low = 0;
	let high = total;
	while (low < high) {
		const mid = Math.floor((low + high) / 2);
		if (stops[mid] <= top) low = mid + 1;
		else high = mid;
	}

	let previous = low - 1;
	while (previous >= 0 && stops[previous] === top) previous--;

	return { current: low, total, previous, next: low < total ? low : -1 };
}
