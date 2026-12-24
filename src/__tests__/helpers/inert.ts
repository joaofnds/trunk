/** Whether `element` sits in an inert region. jsdom keeps `inert` as a property
 *  with no attribute, so no selector can see it. */
export function insideInert(element: HTMLElement): boolean {
	for (
		let node: HTMLElement | null = element;
		node;
		node = node.parentElement
	) {
		if (node.inert) return true;
	}

	return false;
}
