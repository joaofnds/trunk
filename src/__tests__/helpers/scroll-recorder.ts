import { replaceUntilTestEnds } from "./replace-until-test-ends.js";

interface Scroll {
	readonly target: Element;
	readonly top: number | undefined;
}

export function recordScrolls(): readonly Scroll[] {
	const scrolls: Scroll[] = [];
	replaceUntilTestEnds(
		Element.prototype,
		"scrollTo",
		function (this: Element, options?: ScrollToOptions | number) {
			const top = typeof options === "object" ? options.top : undefined;
			scrolls.push({ target: this, top });
		},
	);

	return scrolls;
}

export function recordScrollTops(): () => (number | undefined)[] {
	const scrolls = recordScrolls();

	return () => scrolls.map(({ top }) => top);
}
