/** The one of `elements` on screen. A graph stays mounted under a diff, and a
 *  tab under the one that covers it, so an element can be in the page and not be
 *  shown. */
export function inShownTab(elements: readonly HTMLElement[]): HTMLElement {
	const shown = elements.filter(
		(element) => element.closest(".invisible") === null,
	);
	if (shown.length !== 1) {
		throw new Error(
			`${shown.length} of ${elements.length} elements are on screen`,
		);
	}

	return shown[0];
}
