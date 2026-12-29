import type { ThreadReadingPosition } from "../review/diff-thread-position.js";

export interface RowLanding {
	readonly pixelsAbove: number;
	readonly onsettled: () => void;
}

export interface DiffListHandle {
	isReady(): boolean;
	focus(): void;
	readingThread(): ThreadReadingPosition | null;
	restoreThread(position: ThreadReadingPosition): boolean;
	preservePosition(update: () => void): void;
	topIndex(): number;
	indexBelowTop(distance: number): number;
	firstWholeIndex(): number;
	verticalScrollRevision(): number;
	revealIndex(index: number): void;
	revealSearchRow(index: number, onrevealed: (mark: HTMLElement) => void): void;
	scrollToIndex(index: number, landing?: RowLanding): void;
}
