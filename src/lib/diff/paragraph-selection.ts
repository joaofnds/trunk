/** Makes a triple click select the paragraph it lands on and nothing more.
 *  WebKit adds the break after the paragraph by moving the selection's end to
 *  the next selectable position, and the page is unselectable outside its
 *  islands of text, so that position can lie past a whole diff, in the commit
 *  message. A press with a modifier keeps the engine's own handling. */
export function installParagraphSelection(document: Document) {
	function press(event: MouseEvent) {
		if (event.detail !== 3 || event.button !== 0) return;
		if (event.shiftKey || event.metaKey || event.ctrlKey || event.altKey) {
			return;
		}

		const target = event.target instanceof Element ? event.target : null;
		if (!target || !selectable(target) || editable(target)) return;

		event.preventDefault();
		document.getSelection()?.selectAllChildren(paragraphOf(target));
	}

	document.addEventListener("mousedown", press, true);
	return () => document.removeEventListener("mousedown", press, true);
}

/** The nearest block around `element` whose text a reader can select. */
function paragraphOf(element: Element): Element {
	let paragraph = element;
	while (
		inline(paragraph) &&
		paragraph.parentElement &&
		selectable(paragraph.parentElement)
	) {
		paragraph = paragraph.parentElement;
	}
	return paragraph;
}

function inline(element: Element): boolean {
	const display = getComputedStyle(element).display;
	return display.startsWith("inline") || display === "contents";
}

function selectable(element: Element): boolean {
	const style = getComputedStyle(element);
	return (style.webkitUserSelect || style.userSelect) !== "none";
}

function editable(element: Element): boolean {
	return (
		element instanceof HTMLInputElement ||
		element instanceof HTMLTextAreaElement ||
		(element instanceof HTMLElement && element.isContentEditable)
	);
}
