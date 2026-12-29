import { FakeIntersectionObserver } from "./fake-intersection-observer.js";
import { mediaThatPrefers } from "./motion-preference.js";
import { installTextCanvas } from "./text-canvas.js";

/** Gives the page what every WebView has and jsdom lacks. A test file runs it once, before
 *  its tests. */
export function fillInPlatform(): void {
	fillInDialogs();
	fillInMotion();
	fillInScrolling();
	fillInLayout();
	installTextCanvas();
}

const FOCUSABLE =
	'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]';

function fillInDialogs(): void {
	HTMLDialogElement.prototype.showModal = function showModal() {
		this.setAttribute("open", "");
		const control =
			this.querySelector<HTMLElement>("[autofocus]") ??
			this.querySelector<HTMLElement>(FOCUSABLE);
		control?.focus();
	};
	HTMLDialogElement.prototype.show = function show() {
		this.setAttribute("open", "");
	};
	HTMLDialogElement.prototype.close = function close() {
		this.removeAttribute("open");
	};
}

/** The user asks for reduced motion, and an animation the app starts all the same is over
 *  at once. */
function fillInMotion(): void {
	window.matchMedia = mediaThatPrefers({ reducedMotion: true });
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

function fillInScrolling(): void {
	Element.prototype.scrollTo = () => {};
	Element.prototype.scrollIntoView = () => {};
}

/** Nothing is laid out, so nothing is at a point, no text is drawn anywhere, and no size or
 *  place is ever reported until a test says what is where. */
function fillInLayout(): void {
	document.elementFromPoint = () => null;
	Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
	globalThis.IntersectionObserver = FakeIntersectionObserver;
	globalThis.ResizeObserver = class implements ResizeObserver {
		observe() {}
		unobserve() {}
		disconnect() {}
	};
}
