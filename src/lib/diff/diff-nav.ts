import type { ThreadId } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import { partitionPoint } from "../partition-point.js";
import type { ThreadReadingPosition } from "../review/diff-thread-position.js";
import type { HunkLine, ReadingLine, ThreadStart } from "./diff-row-lookup.js";
import type { DiffRow } from "./diff-rows.js";

/** The row a jump targets is usually not mounted when the jump happens, so
 *  navigation goes through row indices rather than `scrollIntoView` on a
 *  bound node. */
export interface DiffNav {
	searchRows(): readonly DiffRow[];
	revealSearchRow(row: number, onrevealed: (mark: HTMLElement) => void): void;
	isReady(): boolean;
	focus(): void;
	scrollToHunk(hunkIndex: number): void;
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
	const position = stopPosition(stops, { from: top, to: top }, last);
	return direction === 1 ? position.next : position.previous;
}

/** A jump to any stop within it leaves the view where it is. */
interface Here {
	readonly from: number;
	readonly to: number;
}

export function stopPosition(
	stops: readonly number[],
	here: Here,
	last: StopJump | null,
): StopPosition {
	const total = stops.length;
	if (last !== null && last.top === here.to && last.ordinal < total) {
		const current = last.ordinal + 1;
		return {
			current,
			total,
			previous: last.ordinal - 1,
			next: current < total ? current : -1,
		};
	}

	// Scrolling updates the toolbar every frame, even on a file with thousands of stops.
	const current = partitionPoint(stops, (stop) => stop <= here.to);

	let previous = current - 1;
	while (previous >= 0 && itemAt(stops, previous) >= here.from) previous--;

	return { current, total, previous, next: current < total ? current : -1 };
}
