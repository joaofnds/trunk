import { flushSync, tick } from "svelte";
import {
	type ThreadReadingPosition,
	threadPositionAt,
	threadPositionTarget,
} from "../review/diff-thread-position.js";
import type { DiffListHeights } from "./diff-list-heights.svelte.js";
import type { DiffListViewport } from "./diff-list-viewport.svelte.js";

const MEASURED_ROW = "[data-measured-row]";

/** An element at the top of the viewport, and how far below its top edge the
 *  viewport starts. */
interface ElementAnchor {
	readonly element: Element;
	readonly offset: number;
}

/** What the reader has at the top of the viewport. */
interface Anchor {
	readonly index: number;
	readonly offset: number;
	readonly element: ElementAnchor | null;
}

/** Keeps the reader's place in a diff's list while the rows around it change
 *  height: the part of a conversation at the top of the viewport, or the
 *  control with the focus. Construct during component initialisation. */
export class DiffListPlace {
	#reading: ElementAnchor | null = null;
	#focused: ElementAnchor | null = null;
	#thread: ThreadReadingPosition | null = null;
	/** Where the list was scrolled to when it remembered them. */
	#rememberedAt = 0;

	constructor(
		private readonly heights: DiffListHeights,
		private readonly viewport: DiffListViewport,
	) {
		$effect(() => this.#remember());
	}

	/** Where in a conversation the viewport starts. */
	get thread(): ThreadReadingPosition | null {
		if (this.#thread === null) return null;

		return { ...this.#thread, offset: this.#thread.offset + this.#scrolled };
	}

	/** Returns to a place in a conversation, unless it is no longer listed. */
	restoreThread(position: ThreadReadingPosition): boolean {
		const rows = this.viewport.rows;
		const target = rows && threadPositionTarget(rows, position);
		if (!target) return false;

		this.viewport.scrollTo(this.viewport.placeOf(target) + position.offset);
		return true;
	}

	/** Runs `publish`, which moves the rows at once. */
	keep(publish: () => void): void {
		const anchor = this.#capture();
		const top = this.viewport.element?.scrollTop ?? this.viewport.top;
		flushSync(() => {
			publish();
			if (!anchor) this.viewport.record(top);
		});

		if (anchor) this.#restore(anchor);
	}

	/** Runs `update`, which moves the rows once they are drawn again. */
	keepThrough(update: () => void): void {
		const anchor = this.#capture();
		const revision = this.viewport.revision;
		update();
		if (!anchor) return;

		void tick().then(() => {
			if (!this.viewport.element || revision !== this.viewport.revision) return;

			this.heights.sync();
			this.#restore(anchor);
		});
	}

	/** Brings a control that took the focus into view. */
	async followFocus(target: EventTarget | null): Promise<void> {
		if (!(target instanceof HTMLElement) || !target.closest(MEASURED_ROW)) {
			return;
		}

		this.#remember();
		await this.#revealFocused(target);
	}

	/** Keeps the control with the focus in view once the viewport resized. */
	followResize(): void {
		const active = this.#focused?.element;
		if (active instanceof HTMLElement && active === document.activeElement) {
			void this.#revealFocused(active);
		}
	}

	/** Takes the focus off a control scrolled out of the rows drawn. */
	releaseHiddenFocus(): void {
		const { element, shown } = this.viewport;
		const active = document.activeElement;
		const row = element?.contains(active)
			? active?.closest<HTMLElement>(MEASURED_ROW)
			: null;
		const index = row ? this.heights.indexOf(row) : undefined;
		if (index !== undefined && (index < shown.start || index >= shown.end)) {
			element?.focus({ preventScroll: true });
		}
	}

	get #scrolled(): number {
		return this.viewport.renderedTop - this.#rememberedAt;
	}

	#remember(): void {
		// Read before the return below, so the next scroll remembers again.
		const scrolledTo = this.viewport.renderedTop;
		// A row that grew above the viewport has pushed other text to its top,
		// which is not what the reader has there once the place is restored.
		if (!this.heights.settled) return;

		this.#reading = null;
		this.#focused = null;
		this.#thread = null;
		this.#rememberedAt = scrolledTo;
		const element = this.viewport.element;
		if (!element || !this.heights.ready || !this.heights.measuring) return;

		const row = this.#measuredRowAtTop();
		const focused = this.#focusedControl();
		if (!row && !focused) return;

		const top = element.getBoundingClientRect().top;
		const reading = row && threadPositionAt(row, top);
		if (reading) {
			this.#thread = reading.position;
			this.#reading = {
				element: reading.element,
				offset: reading.position.offset,
			};
		}
		if (focused) {
			const box = focused.getBoundingClientRect();
			if (box.bottom > top && box.top < top + this.viewport.height) {
				this.#focused = { element: focused, offset: top - box.top };
			}
		}
	}

	#measuredRowAtTop(): Element | null {
		const key = this.heights.keyAt(this.viewport.renderedTopIndex());
		if (key === null) return null;

		return (
			this.viewport.rows?.querySelector(
				`[data-measured-row="${CSS.escape(key)}"]`,
			) ?? null
		);
	}

	#focusedControl(): Element | null {
		const active = document.activeElement;
		return active?.closest(MEASURED_ROW) &&
			this.viewport.element?.contains(active)
			? active
			: null;
	}

	/** Nothing while a scroll the list has not taken in yet is under way. */
	#capture(): Anchor | null {
		const { element, top } = this.viewport;
		if (!element || !this.heights.ready || element.scrollTop !== top) {
			return null;
		}

		const index = this.viewport.topIndex();
		const focused =
			this.#focused?.element === document.activeElement ? this.#focused : null;
		const remembered = focused ?? this.#reading;
		return {
			index,
			offset: top - this.heights.offsets[index],
			element: remembered && {
				element: remembered.element,
				offset: remembered.offset + this.#scrolled,
			},
		};
	}

	#restore({ index, offset, element: anchored }: Anchor): void {
		const top =
			anchored && this.viewport.rows?.contains(anchored.element)
				? this.viewport.placeOf(anchored.element) + anchored.offset
				: this.heights.offsets[index] + offset;
		this.viewport.scrollTo(top);

		if (
			anchored?.element instanceof HTMLElement &&
			anchored.element === document.activeElement
		) {
			void this.#revealFocused(anchored.element);
		}
	}

	async #revealFocused(target: HTMLElement): Promise<void> {
		await tick();
		if (
			target !== document.activeElement ||
			!this.heights.ready ||
			!this.viewport.rows?.contains(target)
		) {
			return;
		}

		this.heights.sync();
		const top = this.viewport.placeOf(target);
		this.viewport.reveal(top, top + target.getBoundingClientRect().height);
	}
}
