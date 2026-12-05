import "@testing-library/jest-dom/vitest";
import { FakeIntersectionObserver } from "./src/__tests__/helpers/fake-intersection-observer.js";
import { installDialog } from "./tests/app/harness/dom.js";

// jsdom does not implement ResizeObserver — stub it globally for VirtualList etc.
if (typeof globalThis.ResizeObserver === "undefined") {
	globalThis.ResizeObserver = class {
		observe() {}
		unobserve() {}
		disconnect() {}
	} as unknown as typeof ResizeObserver;
}

// jsdom does not implement IntersectionObserver. The Fake reports only what a test tells it to.
if (typeof globalThis.IntersectionObserver === "undefined") {
	globalThis.IntersectionObserver = FakeIntersectionObserver;
}

installDialog();

// jsdom does not implement Element.prototype.animate — stub for Svelte transitions (slide, fly, etc.)
if (typeof Element.prototype.animate === "undefined") {
	Element.prototype.animate = () =>
		({
			finished: Promise.resolve(),
			cancel() {},
			play() {},
			pause() {},
			reverse() {},
			addEventListener() {},
			removeEventListener() {},
			onfinish: null,
			oncancel: null,
		}) as unknown as Animation;
}
