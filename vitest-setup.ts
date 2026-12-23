import "@testing-library/jest-dom/vitest";
import { configure } from "@testing-library/svelte";
import { beforeEach } from "vitest";
import { dismissToasts } from "./src/__tests__/helpers/dismiss-toasts.js";
import { FakeIntersectionObserver } from "./src/__tests__/helpers/fake-intersection-observer.js";
import { installTextCanvas } from "./src/__tests__/helpers/text-canvas.js";
import { installDialog } from "./tests/app/harness/dom.js";

// A `findBy` or `waitFor` gives up after this long. The library's 1 s let a
// machine busy with other work fail a RepoView mount that takes 250 ms at rest,
// so the bound sits just under Vitest's 5 s test timeout, where the query still
// reports what it looked for.
configure({ asyncUtilTimeout: 4000 });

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

// jsdom lays nothing out and does not implement elementFromPoint, so no point has an element.
if (typeof document.elementFromPoint === "undefined") {
	document.elementFromPoint = () => null;
}

installDialog();
installTextCanvas();

// The window keeps one list of toasts, which outlives the test that showed them.
beforeEach(dismissToasts);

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
