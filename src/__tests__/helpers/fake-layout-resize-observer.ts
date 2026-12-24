/** The browser's ResizeObserver, which jsdom does not have. It reports an element at
 *  its laid-out size, and only when the test says that size changed. */
export class FakeLayoutResizeObserver implements ResizeObserver {
	static readonly #live = new Set<FakeLayoutResizeObserver>();
	readonly #observed = new Set<Element>();
	readonly #callback: ResizeObserverCallback;

	constructor(callback: ResizeObserverCallback) {
		this.#callback = callback;
	}

	observe(target: Element): void {
		this.#observed.add(target);
		FakeLayoutResizeObserver.#live.add(this);
	}

	unobserve(target: Element): void {
		this.#observed.delete(target);
	}

	disconnect(): void {
		this.#observed.clear();
		FakeLayoutResizeObserver.#live.delete(this);
	}

	static resize(target: Element): void {
		const contentRect = target.getBoundingClientRect();
		const box = {
			blockSize: contentRect.height,
			inlineSize: contentRect.width,
		};
		const entry: ResizeObserverEntry = {
			target,
			contentRect,
			borderBoxSize: [box],
			contentBoxSize: [box],
			devicePixelContentBoxSize: [box],
		};

		for (const observer of FakeLayoutResizeObserver.#live) {
			if (!observer.#observed.has(target)) continue;

			observer.#callback([entry], observer);
		}
	}

	static reset(): void {
		for (const observer of FakeLayoutResizeObserver.#live) {
			observer.disconnect();
		}
	}
}
