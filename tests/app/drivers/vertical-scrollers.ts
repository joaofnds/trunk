const SCROLLS = ["auto", "scroll"];

export function scrollsVertically(element: Element): boolean {
	const { overflow, overflowY } = getComputedStyle(element);
	return SCROLLS.includes(overflowY) || SCROLLS.includes(overflow);
}

export function verticalScrollersAround(element: Element): Element[] {
	const scrollers: Element[] = [];
	for (
		let around = element.parentElement;
		around;
		around = around.parentElement
	) {
		if (scrollsVertically(around)) scrollers.push(around);
	}

	return scrollers;
}
