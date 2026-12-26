/**
 * Asks for the menu of what the keys act on, by raising the event a right-click
 * on it raises, so whatever answers the pointer answers the keyboard too.
 */
export function openFocusedMenu(): void {
	const focused = document.activeElement;
	if (focused === null) return;

	const target = selectedEntry(focused) ?? focused;
	const { left, bottom } = target.getBoundingClientRect();

	target.dispatchEvent(
		new MouseEvent("contextmenu", {
			bubbles: true,
			cancelable: true,
			clientX: left,
			clientY: bottom,
		}),
	);
}

/** A list that holds the focus itself hands its keys to its selected entry. Two
 *  selected entries, as a comparison leaves in the graph, name none to act on. */
function selectedEntry(focused: Element): Element | undefined {
	if (!focused.matches('[role="listbox"], [role="tree"]')) return undefined;

	const selected = focused.querySelectorAll('[aria-selected="true"]');

	return selected.length === 1 ? selected[0] : undefined;
}
