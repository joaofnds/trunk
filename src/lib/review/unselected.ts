/** Changes an element once no selection reaches into it, since a change to
 *  selected text drops the selection. Returns a function that calls the change
 *  off. */
export function whenUnselected(
	element: HTMLElement,
	change: () => void,
): () => void {
	const waiting = new AbortController();
	const tryChange = () => {
		if (isSelected(element)) return;

		waiting.abort();
		change();
	};
	document.addEventListener("selectionchange", tryChange, {
		signal: waiting.signal,
	});
	tryChange();

	return () => waiting.abort();
}

function isSelected(element: HTMLElement): boolean {
	const selection = document.getSelection();
	if (!selection || selection.isCollapsed) return false;

	return selection.containsNode(element, true);
}
