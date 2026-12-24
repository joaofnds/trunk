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

class WatchedLine {
	constructor(
		private readonly line: { readonly key: string; readonly estimate: number },
		private readonly heights: Map<string, number>,
	) {}

	/** Keeps the line's height, or says it is the one already known. */
	keep(height: number): boolean {
		const { key, estimate } = this.line;
		if ((this.heights.get(key) ?? estimate) === height) return false;

		if (height === estimate) this.heights.delete(key);
		else this.heights.set(key, height);

		return true;
	}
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
	watch({
		key,
		text,
	}: {
		readonly key: string;
		readonly text: string;
	}): Attachment<HTMLElement> {
		return (cell) => {
			const columns = this.view.columns();
			if (!columns) return;

			const estimate = mergeLineHeight(text, columns);
			this.#watched.set(
				cell,
				new WatchedLine({ key, estimate }, this.#heights),
			);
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

	#keep({ target, contentRect }: ResizeObserverEntry): boolean {
		const line = this.#watched.get(target);
		if (!line || !target.isConnected) return false;

		return line.keep(Math.max(MERGE_LINE_HEIGHT, contentRect.height));
	}
}
