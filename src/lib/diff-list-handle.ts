import type { ThreadReadingPosition } from "./diff-thread-position.js";

/** What the mounted list lets the view around it ask for. */
export interface DiffListHandle {
	isReady(): boolean;
	readingThread(): ThreadReadingPosition | null;
	restoreThread(position: ThreadReadingPosition): boolean;
	preservePosition(update: () => void): void;
	topIndex(): number;
	firstWholeIndex(): number;
	verticalScrollRevision(): number;
	anchorTo(index: number): void;
	revealIndex(index: number): void;
	revealSearchRow(
		index: number,
		onrevealed?: (mark: HTMLElement) => void,
	): void;
	scrollToIndex(index: number, onsettled?: () => void): void;
}
