import { assert } from "vitest";

export function shownElement(selector: string): HTMLElement {
	const element = document.querySelector<HTMLElement>(selector);
	assert(element, `no ${selector} on screen`);

	return element;
}
