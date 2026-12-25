export function textsOf(container: Element, selector: string): string[] {
	return Array.from(
		container.querySelectorAll(selector),
		(element) => element.textContent ?? "",
	);
}
