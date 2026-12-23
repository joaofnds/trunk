import { onTestFinished } from "vitest";

interface Scroll {
	readonly target: Element;
	readonly top: number | undefined;
}

/** Every scroll asked of an element through `scrollTo` until the test ends, oldest
 *  first. jsdom lays nothing out, so nothing moves. */
export function recordScrolls(): Scroll[] {
	const scrolls: Scroll[] = [];
	const native = Element.prototype.scrollTo;
	onTestFinished(() => {
		Element.prototype.scrollTo = native;
	});
	Element.prototype.scrollTo = function scrollTo(
		this: Element,
		options?: ScrollToOptions | number,
	) {
		const top = typeof options === "object" ? options.top : undefined;
		scrolls.push({ target: this, top });
	};

	return scrolls;
}
