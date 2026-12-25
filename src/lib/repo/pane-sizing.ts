import { followDrag } from "../pointer-drag.js";

/** A side pane's width and collapse, as the user set them and as they are kept. */
export interface SidePane {
	readonly width: number;
	readonly collapsed: boolean;
	resize(width: number): void;
	/** Keeps the width for the next launch. */
	keepWidth(): void;
	collapse(collapsed: boolean): void;
}

interface PaneSizingOptions {
	readonly pane: SidePane;
	/** Which of the pane's edges its splitter sits on, so which way widens it. */
	readonly splitterEdge: "left" | "right";
	/** The narrowest the pane is drawn open: narrower, it collapses. */
	readonly floor: () => number;
	/** The widest the pane may go, which the room beside it can lower. */
	readonly max: () => number;
	/** The width the layout draws the open pane at, which the room can narrow. */
	readonly drawn: () => number;
	/** Runs before a drag or a step first changes a width, so every pane can adopt its drawn width. */
	readonly beforeresize: () => void;
}

/** A run of narrowing steps, and the width the pane had before the first. */
interface NarrowingSteps {
	readonly from: number;
	readonly floor: number;
}

/**
 * Resizes a side pane from its splitter and its keys.
 *
 * A pane collapses on the way to narrower than its minimum, so the width it
 * last had is one it only passed through. Toggled open, it reopens at the width
 * it had when the narrowing began: where the drag took hold, or before the
 * first of a run of narrowing steps, which any widening, a drag or a change of
 * its minimum ends. A drag or a step that widens a collapsed pane opens it at its
 * minimum instead, keeping a narrower width the minimum already draws it at.
 */
export class PaneSizing {
	#steps: NarrowingSteps | null = null;
	#resizing = false;
	readonly #pane: SidePane;

	constructor(private readonly options: PaneSizingOptions) {
		this.#pane = options.pane;
	}

	get collapsed(): boolean {
		return this.#pane.collapsed;
	}

	/** A keyboard step, in the splitter's own direction: positive moves it right. */
	step(delta: number): void {
		const change = this.#widening(delta);
		if (this.#pane.collapsed && change <= 0) return;

		const width = this.#beginResize();
		if (this.#pane.collapsed) {
			this.#openAtFloor();
		} else {
			this.#stepOpen(change);
		}
		this.#storeIfChangedFrom(width);
	}

	/** Closes the open pane, or reopens a collapsed one at the width it had. */
	toggle(): void {
		this.#pane.collapse(!this.#pane.collapsed);
	}

	// A press that moves nothing leaves every width as the user gave it, so the
	// drawn widths are adopted only once the pointer moves the splitter.
	startResize(press: MouseEvent): void {
		const startWidth = this.#size();
		let widths: { before: number; reopened: number } | null = null;
		let collapsed = false;
		this.#steps = null;

		const drag = (move: MouseEvent) => {
			const moved = move.clientX - press.clientX;
			if (!widths) {
				if (moved === 0) return;

				const before = this.#beginResize();
				widths = { before, reopened: this.#pane.width };
			}
			collapsed = this.#resize(startWidth + this.#widening(moved));
		};
		const release = () => {
			if (!widths) return;

			if (collapsed) this.#pane.resize(widths.reopened);
			this.#storeIfChangedFrom(widths.before);
		};
		followDrag(press, drag, release);
	}

	/**
	 * Takes a width the layout narrowed the open pane to as its own, and stores
	 * it unless the pane is the one being resized, which stores its width once
	 * the resize ends. A pane drawn wider than its width, at its floor, keeps
	 * its width.
	 * Read every pane's drawn width before adopting any: adopting one re-fits
	 * the others.
	 */
	adopt(drawn: number): void {
		if (this.#pane.collapsed || drawn >= this.#pane.width) return;

		this.#pane.resize(drawn);
		if (!this.#resizing) this.#pane.keepWidth();
	}

	/** How much moving the splitter right by `delta` widens the pane. */
	#widening(delta: number): number {
		return this.options.splitterEdge === "right" ? delta : -delta;
	}

	#size(): number {
		return this.#pane.collapsed ? 0 : this.options.drawn();
	}

	/** Adopts every pane's drawn width, and returns this pane's width from before. */
	#beginResize(): number {
		const width = this.#pane.width;
		this.#resizing = true;
		this.options.beforeresize();
		this.#resizing = false;
		return width;
	}

	#stepOpen(change: number): void {
		const floor = this.options.floor();
		const from =
			this.#steps?.floor === floor ? this.#steps.from : this.#pane.width;
		this.#steps = change > 0 ? null : { from, floor };
		if (!this.#resize(this.#size() + change)) return;

		this.#steps = null;
		if (from !== this.#pane.width) this.#pane.resize(from);
	}

	#openAtFloor(): void {
		this.#steps = null;
		this.#setCollapsed(false);
		const floor = this.options.floor();
		if (this.#pane.width > floor) this.#pane.resize(floor);
	}

	/** Reports whether the width collapsed the pane. */
	#resize(width: number): boolean {
		const floor = this.options.floor();
		if (width < floor) {
			this.#setCollapsed(true);
			return true;
		}

		this.#setCollapsed(false);
		this.#pane.resize(Math.max(floor, Math.min(this.options.max(), width)));
		return false;
	}

	#setCollapsed(collapsed: boolean): void {
		if (this.#pane.collapsed !== collapsed) {
			this.#pane.collapse(collapsed);
		}
	}

	#storeIfChangedFrom(width: number): void {
		if (this.#pane.width !== width) this.#pane.keepWidth();
	}
}
