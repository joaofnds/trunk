/** Brings what opens below the end of a scrolled list into it. */
export function revealOnOpen(node: Element) {
	node.scrollIntoView({ block: "nearest" });
}
