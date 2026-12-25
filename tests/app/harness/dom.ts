import { FakeIntersectionObserver } from "../../../src/__tests__/helpers/fake-intersection-observer.js";
import { installTextCanvas } from "../../../src/__tests__/helpers/text-canvas.js";
import {
	restoreVirtualListLayout,
	stubVirtualListLayout,
} from "../../../src/__tests__/helpers/virtual-list-layout.js";

export function installDomPolyfills(options: DomOptions = {}): void {
	installDialog();
	installAnimate();
	installReducedMotion();
	installScrolling();
	installLayout(options);
	installTextCanvas();
	installTextBoxes();
	installIntersection();
}

interface DomOptions {
	readonly viewportHeight?: number | undefined;
}

const FOCUSABLE =
	'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]';

export function installDialog(): void {
	if (typeof HTMLDialogElement === "undefined") return;

	if (typeof HTMLDialogElement.prototype.showModal !== "function") {
		HTMLDialogElement.prototype.showModal = function showModal() {
			this.setAttribute("open", "");
			const control =
				this.querySelector<HTMLElement>("[autofocus]") ??
				this.querySelector<HTMLElement>(FOCUSABLE);
			control?.focus();
		};
	}
	if (typeof HTMLDialogElement.prototype.show !== "function") {
		HTMLDialogElement.prototype.show = function show() {
			this.setAttribute("open", "");
		};
	}
	if (typeof HTMLDialogElement.prototype.close !== "function") {
		HTMLDialogElement.prototype.close = function close() {
			this.removeAttribute("open");
		};
	}
}

function installAnimate(): void {
	if (typeof Element.prototype.animate !== "undefined") return;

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

let originalMatchMedia: typeof window.matchMedia | undefined;
let hadMatchMedia = false;

function installReducedMotion(): void {
	hadMatchMedia = "matchMedia" in window;
	originalMatchMedia = window.matchMedia;
	window.matchMedia = (query) =>
		({
			matches: query === "(prefers-reduced-motion: reduce)",
			media: query,
			onchange: null,
			addListener() {},
			removeListener() {},
			addEventListener() {},
			removeEventListener() {},
			dispatchEvent: () => false,
		}) as MediaQueryList;
}

function installScrolling(): void {
	if (typeof Element.prototype.scrollTo === "undefined") {
		Element.prototype.scrollTo = () => {};
	}
	if (typeof Element.prototype.scrollIntoView === "undefined") {
		Element.prototype.scrollIntoView = () => {};
	}
}

/**
 * Measures by role rather than answering one height for every element, and
 * installs the `ResizeObserver` that reports its observations. Both come from
 * `src/__tests__/helpers/virtual-list-layout.ts`, which the render-golden mount
 * shares. A stub that conflates the viewport with the rows it holds makes the
 * list measure a row as tall as the whole viewport, so one row fills it, the
 * visible range never leaves 0, and no test here can scroll anything.
 */
function installLayout(options: DomOptions): void {
	stubVirtualListLayout({ viewportHeight: options.viewportHeight });
}

export function restoreDomPolyfills(): void {
	restoreVirtualListLayout();
	if (hadMatchMedia && originalMatchMedia) {
		window.matchMedia = originalMatchMedia;
	} else {
		Reflect.deleteProperty(window, "matchMedia");
	}
}

/** Reports nothing until a driver enters an element, so the review panel
 *  marks a reply seen against the real host only when a test shows it. */
function installIntersection(): void {
	if (typeof globalThis.IntersectionObserver !== "undefined") return;

	globalThis.IntersectionObserver = FakeIntersectionObserver;
}

/** jsdom has no `Range.getClientRects`. It lays out nothing, so a range's
 *  text is drawn nowhere, and a line's credit always finds room beside it. */
function installTextBoxes(): void {
	if (typeof Range.prototype.getClientRects === "function") return;

	Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
}
