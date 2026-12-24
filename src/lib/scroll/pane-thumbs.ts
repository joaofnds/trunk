import type { Scheduler } from "../scheduler.js";
import { horizontal, type ScrollAxis, vertical } from "./scroll-axis.js";
import { type Pan, panAxis } from "./scroll-pan.js";
import { ScrollbarThumb } from "./scrollbar-thumb.js";

const LINGER_MS = 900;

/** The thumbs one pane shows, which come and go together: one for each way it
 *  scrolled and for each pan in it that moved. */
export class PaneThumbs {
	readonly #thumbs = new Map<"vertical" | "horizontal" | Pan, ScrollbarThumb>();
	#linger: number | undefined;

	constructor(
		private readonly pane: HTMLElement,
		private readonly scheduler: Scheduler,
		private readonly onfaded: () => void,
	) {}

	showVertical(): void {
		this.#show("vertical", () => vertical);
	}

	showHorizontal(): void {
		this.#show("horizontal", () => horizontal);
	}

	showPan(pan: Pan): void {
		this.#show(pan, () => panAxis(pan));
	}

	/** Repaints the thumbs whose place depends on where the pane scrolled. */
	followPane(): void {
		for (const thumb of this.#thumbs.values()) {
			if (thumb.axis.movesWithPane) thumb.paint();
		}
	}

	follow(event: PointerEvent): void {
		for (const thumb of this.#thumbs.values()) thumb.follow(event);
	}

	release(): void {
		for (const thumb of this.#thumbs.values()) thumb.release();
	}

	/** Lets the thumbs fade unless one is being dragged. */
	settle(): void {
		this.#hold();
		if (this.#dragged) return;

		this.#linger = this.scheduler.setTimeout(() => {
			this.remove();
			this.onfaded();
		}, LINGER_MS);
	}

	remove(): void {
		this.#hold();
		for (const thumb of this.#thumbs.values()) thumb.remove();
		this.#thumbs.clear();
	}

	get #dragged(): boolean {
		return Array.from(this.#thumbs.values()).some((thumb) => thumb.dragged);
	}

	#show(key: "vertical" | "horizontal" | Pan, axis: () => ScrollAxis): void {
		let thumb = this.#thumbs.get(key);
		if (!thumb) {
			thumb = new ScrollbarThumb(this.pane, axis(), {
				onhold: () => this.#hold(),
				onleave: () => this.settle(),
			});
			this.#thumbs.set(key, thumb);
		}
		thumb.paint();
	}

	#hold(): void {
		if (this.#linger !== undefined) this.scheduler.clearTimeout(this.#linger);
		this.#linger = undefined;
	}
}
