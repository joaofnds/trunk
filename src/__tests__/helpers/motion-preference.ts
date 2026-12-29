import { replaceUntilTestEnds } from "./replace-until-test-ends.js";

export function setReducedMotion(reducedMotion: boolean): void {
	replaceUntilTestEnds(
		window,
		"matchMedia",
		mediaThatPrefers({ reducedMotion }),
	);
}

export function mediaThatPrefers({
	reducedMotion,
}: {
	readonly reducedMotion: boolean;
}): typeof window.matchMedia {
	return (query) =>
		({
			matches: reducedMotion && query === "(prefers-reduced-motion: reduce)",
			media: query,
			onchange: null,
			addListener() {},
			removeListener() {},
			addEventListener() {},
			removeEventListener() {},
			dispatchEvent: () => false,
		}) as MediaQueryList;
}
