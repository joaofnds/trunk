import { tick } from "svelte";
import { FakeIntersectionObserver } from "./fake-intersection-observer.js";

function firstObserved(parent: Element): Element | undefined {
	return Array.from(parent.querySelectorAll("span")).find((span) =>
		FakeIntersectionObserver.observes(span),
	);
}

/** Scrolls the first stretch of a long text in `parent` into view, with every
 *  smaller stretch it starts with, and returns it. */
export async function revealFirstStretch(parent: Element): Promise<Element> {
	await tick();
	const first = firstObserved(parent);
	if (!first) throw new Error("no stretch of the text waits to be seen");

	let inView: Element | undefined = first;
	while (inView) {
		FakeIntersectionObserver.enter(inView);
		await tick();
		inView = firstObserved(inView);
	}

	return first;
}
