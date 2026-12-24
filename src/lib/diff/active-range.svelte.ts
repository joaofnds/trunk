/** Which conversation's lines a diff marks: the one the pointer or the focus is
 *  on, whichever moved last. Construct during component initialisation. */
export class ActiveRange {
	#hovered = $state<string | null>(null);
	#focused = $state<string | null>(null);
	#lastInput = $state<"pointer" | "focus">("pointer");
	readonly #holdsFocus = $derived(this.#focused !== null);
	readonly threadId = $derived(
		this.#lastInput === "pointer"
			? (this.#hovered ?? this.#focused)
			: (this.#focused ?? this.#hovered),
	);

	constructor(private readonly viewport: () => HTMLElement | null) {
		$effect(() => this.#followRemovals());
	}

	readonly onpointerover = (event: PointerEvent) =>
		this.#hover(event, event.target);

	readonly onpointerout = (event: PointerEvent) =>
		this.#hover(event, event.relatedTarget);

	readonly onpointermove = (event: PointerEvent) => {
		if (
			this.#lastInput === "focus" &&
			this.#hovered !== null &&
			event.pointerType !== "touch" &&
			threadOf(event.target) === this.#hovered
		) {
			this.#lastInput = "pointer";
		}
	};

	focusIn(target: EventTarget | null): void {
		this.#focused = threadOf(target);
		this.#lastInput = "focus";
	}

	readonly onfocusout = (event: FocusEvent) => {
		this.#focused = this.#threadWithin(event.relatedTarget);
	};

	#hover(event: PointerEvent, target: EventTarget | null): void {
		if (event.pointerType !== "touch") {
			this.#hovered = this.#threadWithin(target);
		}
	}

	#threadWithin(target: EventTarget | null): string | null {
		return target instanceof Node && this.viewport()?.contains(target)
			? threadOf(target)
			: null;
	}

	/** Removing a focused editor can move the focus to the body with no
	 *  `focusout`. */
	#followRemovals(): (() => void) | undefined {
		const viewport = this.viewport();
		if (!viewport || !this.#holdsFocus) return undefined;

		const observer = new MutationObserver(() => {
			this.#focused = this.#threadWithin(document.activeElement);
		});
		observer.observe(viewport, { childList: true, subtree: true });

		return () => observer.disconnect();
	}
}

function threadOf(target: EventTarget | null): string | null {
	const card =
		target instanceof Element
			? target.closest<HTMLElement>("[data-range-card]")
			: null;
	return card?.dataset.threadId ?? null;
}
