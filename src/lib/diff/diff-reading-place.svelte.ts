import { tick } from "svelte";
import type { ThreadReadingPosition } from "../review/diff-thread-position.js";
import type { DiffListHandle } from "./diff-list-handle.js";
import {
	type ReadingLine,
	readingLineAt,
	rowIndexForReadingLine,
} from "./diff-row-lookup.js";
import type { DiffRowModel } from "./diff-rows.js";

export interface ReadingAnchor {
	readonly line: ReadingLine | null;
	readonly thread: ThreadReadingPosition | null;
	/** How far down a rendered document is, which has no lines to name. */
	readonly renderedTop: number | null;
}

/** A new one each time, since a view tells one opening from the next by the
 *  anchor's identity. */
export function atTop(): ReadingAnchor {
	return { line: null, thread: null, renderedTop: null };
}

interface ReadingPlaceView {
	readonly model: () => DiffRowModel;
	readonly list: () => DiffListHandle | null;
	/** Where the list opens: a reading line or the top. Applied once per value. */
	readonly startAt: () => ReadingAnchor | null;
	readonly wraps: () => boolean;
}

interface DrawnTop {
	readonly index: number;
	readonly wraps: boolean;
	readonly thread: ThreadReadingPosition | null;
}

/** Where in a diff the reader is, kept across a change of view or of wrapping.
 *  Construct during component initialisation. */
export class DiffReadingPlace {
	/** Compared by identity: the host hands over a new one each time a view
	 *  replaces another, and a list that is ready late still opens where the
	 *  reader was rather than wherever it was scrolled since. */
	#appliedStart: ReadingAnchor | null = null;
	#top: DrawnTop | null = null;
	/** Kept from the last frame drawn rather than computed on request: a host
	 *  asks while replacing this view, by when the rows may already be the next
	 *  view's. */
	#line: ReadingLine | null = null;

	constructor(private readonly view: ReadingPlaceView) {
		$effect(() => this.#open());
		$effect(() => this.#follow());
	}

	get line(): ReadingLine | null {
		return this.#line;
	}

	#open(): void {
		const start = this.view.startAt();
		const list = this.view.list();
		if (!start || start === this.#appliedStart || !list?.isReady()) return;

		this.#appliedStart = start;
		void tick().then(() => {
			if (list !== this.view.list() || start !== this.view.startAt()) return;
			if (start.thread && list.restoreThread(start.thread)) return;

			const line = start.line;
			const index = line ? rowIndexForReadingLine(this.view.model(), line) : 0;
			if (index >= 0) list.scrollToIndex(index);
		});
	}

	/** Wrapping changes every row's height but never which rows there are, so the
	 *  first frame drawn under the other wrap puts the row that was at the top
	 *  back there rather than show another one at the old scroll offset. */
	#follow(): void {
		const list = this.view.list();
		if (!list?.isReady()) return;

		const wraps = this.view.wraps();
		const drawn = this.#top;
		if (drawn && drawn.wraps !== wraps) {
			const restored = drawn.thread && list.restoreThread(drawn.thread);
			if (!restored) list.scrollToIndex(drawn.index);
		}

		const index = list.topIndex();
		this.#top = { index, wraps, thread: list.readingThread() };
		this.#line = readingLineAt(this.view.model(), index);
	}
}
