import { replaceUntilTestEnds } from "./replace-until-test-ends.js";

/** Whether the user asks for reduced motion, until the running test ends. */
export function preferReducedMotion(reduced: boolean): void {
	replaceUntilTestEnds(window, "matchMedia", mediaWithReducedMotion(reduced));
}

export function mediaWithReducedMotion(
	reduced: boolean,
): typeof window.matchMedia {
	return (query) =>
		({
			matches: reduced && query === "(prefers-reduced-motion: reduce)",
			media: query,
			onchange: null,
			addListener() {},
			removeListener() {},
			addEventListener() {},
			removeEventListener() {},
			dispatchEvent: () => false,
		}) as MediaQueryList;
}
