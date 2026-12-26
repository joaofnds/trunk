import { replaceUntilTestEnds } from "./replace-until-test-ends.js";

type Size = Pick<DOMRect, "width" | "height">;
type SizeOf = (target: Element) => Size | undefined;

/**
 * Has each `ResizeObserver` hear of every element it observes, once soon after it begins
 * to and again on each `report()`, as a browser does and jsdom does not. It goes when the
 * running test ends. An element `sizeOf` has no size for is never heard of.
 */
export function reportSizes(
	sizeOf: SizeOf = (target) => target.getBoundingClientRect(),
): { report(): void } {
	const observers: FakeResizeObserver[] = [];

	replaceUntilTestEnds(
		globalThis,
		"ResizeObserver",
		class extends FakeResizeObserver {
			constructor(callback: ResizeObserverCallback) {
				super(callback, sizeOf);
				observers.push(this);
			}
		},
	);

	return {
		report() {
			for (const observer of observers) observer.report();
		},
	};
}

/** As `reportSizes`, for the elements `reported` picks, all of them `width` wide. */
export function reportWidthOf(
	reported: (target: Element) => boolean,
	width: number,
): { resize(width: number, height?: number): void } {
	let size: Size = { width, height: 0 };
	const sizes = reportSizes((target) => (reported(target) ? size : undefined));

	return {
		resize(next: number, height = 0) {
			size = { width: next, height };
			sizes.report();
		},
	};
}

class FakeResizeObserver implements ResizeObserver {
	readonly #callback: ResizeObserverCallback;
	readonly #sizeOf: SizeOf;
	readonly #observed = new Set<Element>();
	readonly #unheardOf = new Set<Element>();

	constructor(callback: ResizeObserverCallback, sizeOf: SizeOf) {
		this.#callback = callback;
		this.#sizeOf = sizeOf;
	}

	observe(target: Element): void {
		this.#observed.add(target);
		this.#unheardOf.add(target);

		queueMicrotask(() => this.#tellOf(this.#unheardOf));
	}

	unobserve(target: Element): void {
		this.#observed.delete(target);
		this.#unheardOf.delete(target);
	}

	disconnect(): void {
		this.#observed.clear();
		this.#unheardOf.clear();
	}

	report(): void {
		this.#tellOf(this.#observed);
	}

	#tellOf(targets: Iterable<Element>): void {
		const entries = Array.from(targets).flatMap((target) => {
			const size = this.#sizeOf(target);

			return size ? [entryOf(target, size)] : [];
		});
		this.#unheardOf.clear();
		if (entries.length === 0) return;

		this.#callback(entries, this);
	}
}

function entryOf(target: Element, size: Size): ResizeObserverEntry {
	const box = { blockSize: size.height, inlineSize: size.width };

	return {
		target,
		contentRect: new DOMRect(0, 0, size.width, size.height),
		borderBoxSize: [box],
		contentBoxSize: [box],
		devicePixelContentBoxSize: [box],
	};
}
