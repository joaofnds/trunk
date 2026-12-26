import { assert } from "vitest";
import { pressText } from "./press-text.js";

/** Selects from the start of the text `from` opens with to the end of the text `to`
 *  opens with, as dragging over it does. */
export function selectText(
	from: Element | undefined,
	to: Element | undefined = from,
): Selection {
	const start = from?.firstChild;
	const end = to?.firstChild;
	const selection = document.getSelection();
	assert(start && end && selection, "no text to select");

	pressText(start);
	selection.setBaseAndExtent(start, 0, end, end.textContent?.length ?? 0);

	return selection;
}
