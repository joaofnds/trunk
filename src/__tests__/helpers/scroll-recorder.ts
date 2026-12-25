import { onTestFinished } from "vitest";

interface Scroll {
	readonly target: Element;
	readonly top: number | undefined;
}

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
