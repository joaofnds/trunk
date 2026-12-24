import type { Scheduler } from "../scheduler.js";
import {
	type Drop,
	edgeScroll,
	type Point,
	partOfDrag,
	projectDrop,
	scrolledBy,
} from "./strip-drop.js";
import type { StripElements } from "./strip-elements.js";
import type { StripFolds } from "./strip-folds.js";
import type { MovableSlot, Slot } from "./strip-slots.js";
import { dropGroup, dropTab } from "./tab-drops.js";
import type { TabStrip } from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";

const DRAG_DISTANCE = 5;
const FRAME_MS = 1000 / 60;
const LONGEST_FRAME_MS = 32;

interface StripDragView {
	readonly elements: StripElements;
	readonly folds: StripFolds;
	readonly slots: () => readonly Slot[];
	readonly strip: () => TabStrip<TabInfo>;
	readonly onarrange: (strip: TabStrip<TabInfo>) => void;
}

/** A press on a slot, which becomes a drag once the pointer moves far enough. */
interface Press {
	/** The width every tab keeps, unless the press caught a fold under way. */
	readonly width: number | undefined;
	readonly resumeFolds: () => void;
	readonly pointerId: number;
	readonly key: string;
	readonly start: Point;
	readonly grabOffset: number;
	/** Where the drag is, null before the press becomes one. */
	readonly at: Point | null;
}

/** Follows the pointer as it carries a tab or a group along the strip. */
export class StripDrag {
	#press = $state.raw<Press | null>(null);
	#drop = $state.raw<Drop | null>(null);
	#frame: number | null = null;
	#lastScroll: number | null = null;

	readonly #dragging = $derived(
		this.#press !== null && this.#press.at !== null,
	);
	/** The slot the pointer carries, undefined while nothing is dragged. */
	readonly source: MovableSlot | undefined = $derived.by(() => {
		if (!this.#dragging) return undefined;

		const slot = this.view.slots().find(({ key }) => key === this.#press?.key);
		return slot?.kind === "closed" ? undefined : slot;
	});

	constructor(
		private readonly scheduler: Scheduler,
		private readonly view: StripDragView,
	) {
		$effect(() => () => this.clear());
		$effect(() => {
			if (!this.#dragging) return;

			return this.#followResizes();
		});
	}

	get dragging(): boolean {
		return this.#dragging;
	}

	get drop(): Drop | null {
		return this.#drop;
	}

	/** The width a press holds every tab at. */
	get heldWidth(): number | undefined {
		return this.#press?.width;
	}

	carries(slot: Slot): boolean {
		return this.source !== undefined && partOfDrag(slot, this.source);
	}

	press(event: PointerEvent) {
		if (this.#press !== null || event.button !== 0 || !event.isPrimary) return;
		if (this.view.slots().length < 2 || !(event.target instanceof Element)) {
			return;
		}
		if (event.target.closest(".tab-close")) return;

		const { elements, folds } = this.view;
		const slot = event.target.closest<HTMLElement>("[data-slot-key]");
		if (
			slot?.parentElement !== elements.bar ||
			slot.dataset.kind === "closed"
		) {
			return;
		}
		const key = slot.dataset.slotKey;
		if (key === undefined) return;

		const width = folds.moving
			? undefined
			: elements.selectedTab()?.getBoundingClientRect().width;
		this.#press = {
			width,
			resumeFolds: folds.pause(),
			pointerId: event.pointerId,
			key,
			start: pointOf(event),
			grabOffset: event.clientX - slot.getBoundingClientRect().left,
			at: null,
		};
	}

	move(event: PointerEvent) {
		const press = this.#press;
		if (press?.pointerId !== event.pointerId) return;

		// The native webview can report a zero mask throughout a mouse drag.
		if (event.buttons !== 0 && (event.buttons & 1) === 0) {
			this.clear();
			return;
		}

		const at = pointOf(event);
		if (press.at === null) {
			if (!isDrag(press.start, at)) return;

			// Departing tabs are no longer drop targets or part of a dragged group.
			this.view.folds.finishDeparting();
			this.view.elements.bar.setPointerCapture(event.pointerId);
		}

		this.#press = { ...press, at };
		this.schedule();
	}

	release(event: PointerEvent) {
		const press = this.#press;
		if (press?.pointerId !== event.pointerId) return;

		const { source } = this;
		if (source === undefined || event.button !== 0) {
			this.clear();
			return;
		}

		const { elements, slots, strip, onarrange } = this.view;
		const { groups } = strip();
		const { landing, group, trailing } = projectDrop(
			{ slots: slots(), groups, geometry: elements.geometry() },
			{ source, at: pointOf(event), grabOffset: press.grabOffset },
		);
		this.clear();
		if (landing === null) return;
		if (!landing.moved && group?.id === source.group?.id) return;

		onarrange(
			source.kind === "chip"
				? dropGroup(strip(), source.id, landing)
				: dropTab(strip(), source.id, { ...landing, trailing }),
		);
	}

	cancel(event: PointerEvent) {
		if (this.#press?.pointerId === event.pointerId) this.clear();
	}

	lostCapture(event: PointerEvent) {
		if (event.target === this.view.elements.bar) this.cancel(event);
	}

	clear() {
		this.#press?.resumeFolds();
		this.#press = null;
		this.#drop = null;
		if (this.#frame !== null) this.scheduler.cancelFrame(this.#frame);
		this.#frame = null;
		this.#lastScroll = null;
	}

	/** Draws the drop again on the next frame. */
	schedule() {
		if (this.#dragging && this.#frame === null) {
			this.#frame = this.scheduler.requestFrame((now) => this.#preview(now));
		}
	}

	#followResizes() {
		void this.view.slots();
		const { elements } = this.view;
		const observer = new ResizeObserver(() => this.schedule());
		observer.observe(elements.bar);
		for (const slot of elements.slots()) observer.observe(slot);
		this.schedule();

		return () => observer.disconnect();
	}

	#preview(now: number) {
		this.#frame = null;
		const press = this.#press;
		if (!press?.at) return;

		const { source } = this;
		if (source === undefined) {
			this.clear();
			return;
		}

		const { elements, slots, strip } = this.view;
		const measured = elements.geometry();
		const scrolled = this.#scroll({
			speed: edgeScroll(press.at, measured.bounds),
			now,
		});
		this.#drop = projectDrop(
			{
				slots: slots(),
				groups: strip().groups,
				geometry: scrolledBy(measured, scrolled),
			},
			{ source, at: press.at, grabOffset: press.grabOffset },
		);

		this.#lastScroll = scrolled === 0 ? null : now;
		if (scrolled !== 0 || this.#drop.rail?.moving) this.schedule();
	}

	/** Scrolls the strip for one frame at `speed` and answers how far it went. */
	#scroll({
		speed,
		now,
	}: {
		readonly speed: number;
		readonly now: number;
	}): number {
		const { bar } = this.view.elements;
		const limit = this.view.elements.scrollLimit();
		const before = bar.scrollLeft;
		if (speed !== 0) {
			const elapsed =
				this.#lastScroll === null
					? FRAME_MS
					: Math.min(now - this.#lastScroll, LONGEST_FRAME_MS);
			bar.scrollLeft = Math.min(before + speed * (elapsed / 1000), limit);
		} else if (before > limit) {
			bar.scrollLeft = limit;
		}

		return bar.scrollLeft - before;
	}
}

function pointOf(event: PointerEvent): Point {
	return { x: event.clientX, y: event.clientY };
}

function isDrag(start: Point, at: Point): boolean {
	const distance = Math.max(Math.abs(at.x - start.x), Math.abs(at.y - start.y));
	return distance >= DRAG_DISTANCE;
}
