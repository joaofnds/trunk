/** The text of each element in `container` that `selector` matches, in order. */
export function textsOf(container: Element, selector: string): string[] {
	return Array.from(
		container.querySelectorAll(selector),
		(element) => element.textContent ?? "",
	);
}
