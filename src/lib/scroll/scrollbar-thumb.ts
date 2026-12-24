import {
	dragScrollPosition,
	type ScrollAxis,
	thumbGeometry,
} from "./scroll-axis.js";

export const THUMB_CLASS = "scrollbar-overlay-thumb";

interface ThumbPointer {
	/** The pointer rests on the thumb or drags it. */
	onhold(): void;
	/** The pointer went elsewhere or let go. */
	onleave(): void;
}

interface Drag {
	readonly startPointer: number;
	readonly startOffset: number;
	readonly trackLength: number;
	readonly thumbLength: number;
}

/** The thumb that shows how far a pane has scrolled along one axis, and drags
 *  it. */
export class ScrollbarThumb {
	readonly #element = document.createElement("div");
	#drag: Drag | null = null;

	constructor(
		private readonly pane: HTMLElement,
		readonly axis: ScrollAxis,
		private readonly pointer: ThumbPointer,
	) {
		this.#element.className = THUMB_CLASS;
		this.#element.dataset.axis = axis.name;
		this.#element.addEventListener("pointerdown", (event) => this.#grab(event));
		// Without these the linger timer runs out under a cursor that is
		// resting on the thumb, and the thumb vanishes as it is reached for.
		this.#element.addEventListener("pointerenter", () => pointer.onhold());
		this.#element.addEventListener("pointerleave", () => pointer.onleave());
		document.body.appendChild(this.#element);
	}

	get dragged(): boolean {
		return this.#drag !== null;
	}

	paint(): void {
		const geometry = thumbGeometry(this.axis.extent(this.pane));
		this.axis.place(this.#element, { pane: this.pane, geometry });
	}

	remove(): void {
		this.#element.remove();
	}

	/** Scrolls the pane to where the pointer drags the thumb. */
	follow(event: PointerEvent): void {
		if (!this.#drag) return;

		const { startPointer, ...start } = this.#drag;
		const { scrollLength, clientLength } = this.axis.extent(this.pane);
		const offset = dragScrollPosition({
			...start,
			pointerTravel: this.axis.pointerCoordinate(event) - startPointer,
			scrollLength,
			clientLength,
		});
		this.axis.scrollTo(this.pane, offset);
		this.paint();
	}

	release(): void {
		if (!this.#drag) return;

		this.#drag = null;
		this.pointer.onleave();
	}

	#grab(event: PointerEvent): void {
		const extent = this.axis.extent(this.pane);

		this.#drag = {
			startPointer: this.axis.pointerCoordinate(event),
			startOffset: extent.offset,
			trackLength: extent.trackLength,
			thumbLength: thumbGeometry(extent).length,
		};

		this.pointer.onhold();
		event.preventDefault();
	}
}
