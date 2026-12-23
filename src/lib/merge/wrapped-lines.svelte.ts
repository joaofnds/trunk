import { onDestroy } from "svelte";
import type { Attachment } from "svelte/attachments";
import { MERGE_LINE_HEIGHT, mergeLineHeight } from "./merge-line-height.js";

interface WrappedLinesView {
	/** How many columns a line wraps at, or 0 while lines do not wrap. */
	columns(): number;
	/** Reads what the measured heights depend on. They drop when any of it
	 *  changes. */
	readLayout(): void;
}

interface WatchedLine {
	readonly key: string;
	readonly estimate: number;
	readonly heights: Map<string, number>;
}

/** The heights the browser gives wrapped lines where they differ from the
 *  estimate, which a font's glyph widths or a break between two syntax spans
 *  can make them do. Only the lines on screen are measured. Construct during
 *  component initialisation. */
export class WrappedLines {
	readonly #heights = $derived.by(() => {
		this.view.readLayout();
		return new Map<string, number>();
	});
	#measurement = $state(0);
	readonly #watched = new WeakMap<Element, WatchedLine>();
	#observer: ResizeObserver | null = null;

	constructor(private readonly view: WrappedLinesView) {
		onDestroy(() => this.#observer?.disconnect());
	}

	/** The measured height of each line that differs from its estimate. A
	 *  reaction that reads it runs again after each measurement. */
	get heights(): ReadonlyMap<string, number> {
		void this.#measurement;
		return this.#heights;
	}

	/** Counts the measurements that changed a height. */
	get measurement(): number {
		return this.#measurement;
	}

	/** Measures the cell that shows a line. */
	watch(key: string, text: string): Attachment<HTMLElement> {
		return (cell) => {
			const columns = this.view.columns();
			if (!columns) return;

			this.#watched.set(cell, {
				key,
				estimate: mergeLineHeight(text, columns),
				heights: this.#heights,
			});
			this.#observer ??= new ResizeObserver((entries) => this.#read(entries));
			this.#observer.observe(cell);

			return () => {
				this.#observer?.unobserve(cell);
				this.#watched.delete(cell);
			};
		};
	}

	#read(entries: readonly ResizeObserverEntry[]): void {
		const changed = entries.filter((entry) => this.#keep(entry));
		if (changed.length > 0) this.#measurement++;
	}

	/** Keeps a cell's height, or says it is the one already known. */
	#keep({ target, contentRect }: ResizeObserverEntry): boolean {
		const line = this.#watched.get(target);
		if (!line || !target.isConnected) return false;

		const height = Math.max(MERGE_LINE_HEIGHT, contentRect.height);
		if ((line.heights.get(line.key) ?? line.estimate) === height) return false;

		if (height === line.estimate) line.heights.delete(line.key);
		else line.heights.set(line.key, height);
		return true;
	}
}
