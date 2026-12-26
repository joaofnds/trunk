import { insideInert } from "./inert.js";

export function inShownTab(elements: readonly HTMLElement[]): HTMLElement {
	const shown = elements.filter((element) => !insideInert(element));
	if (shown.length !== 1) {
		throw new Error(
			`${shown.length} of ${elements.length} elements are on screen`,
		);
	}

	return shown[0];
}
