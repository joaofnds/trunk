/** A Range measures the content as laid out, so a margin that slides the text
 *  leaves the answer alone. Not a canvas measure, because WebKit serializes a
 *  computed `font` as "". Not clientWidth, because it rounds to a whole pixel
 *  and text that fits would count as cut.
 *
 *  The element carries no padding or border, since the box is its own rect. */
export function textOverrun(element: HTMLElement): number {
	return (
		textOf(element).getBoundingClientRect().width -
		element.getBoundingClientRect().width
	);
}

function textOf(element: HTMLElement): Range {
	const contents = document.createRange();
	contents.selectNodeContents(element);

	return contents;
}

/** Whether any of its text is out of sight, past the edge of a part that cuts its
 *  own or on a line below the ones `el` shows. */
export function hidesText(element: HTMLElement): boolean {
	const parts = Array.from(element.querySelectorAll<HTMLElement>("*"));

	return (
		textOverrun(element) > 0 ||
		hasLineBelow(element) ||
		parts.some((part) => cutsText(part))
	);
}

/** Letters are often drawn taller than their line, so one line's box can start a
 *  little above the end of the line before it. */
function hasLineBelow(element: HTMLElement): boolean {
	const bottom = element.getBoundingClientRect().bottom;
	const lines = Array.from(textOf(element).getClientRects());

	return lines.some((line) => (line.top + line.bottom) / 2 > bottom);
}

function cutsText(part: HTMLElement): boolean {
	return (
		getComputedStyle(part).overflowX !== "visible" && textOverrun(part) > 0
	);
}
