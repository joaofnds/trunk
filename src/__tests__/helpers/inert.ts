/** Whether `element` sits in an inert region. jsdom keeps an `inert` set from
 *  script as a property with no attribute, so no selector can see it. */
export function insideInert(element: Element): boolean {
	for (let node: Element | null = element; node; node = node.parentElement) {
		if (
			node instanceof HTMLElement &&
			(node.inert || node.hasAttribute("inert"))
		) {
			return true;
		}
	}

	return false;
}
