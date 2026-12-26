import { tick } from "svelte";
import { FakeIntersectionObserver } from "../fake-intersection-observer.js";
import { itemOf } from "../tab-strip-parts.js";

export function isTheStrip(element: Element): boolean {
	return element.getAttribute("role") === "tablist";
}

export async function scrolledTo(shown: Record<string, number>): Promise<void> {
	for (const [name, ratio] of Object.entries(shown)) {
		FakeIntersectionObserver.reveal(itemOf(name), ratio);
	}
	await tick();
}
