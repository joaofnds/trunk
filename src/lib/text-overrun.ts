/** A Range measures the content as laid out, so a margin that slides the text
 *  leaves the answer alone. Not a canvas measure, because WebKit serializes a
 *  computed `font` as "". Not clientWidth, because it rounds to a whole pixel
 *  and text that fits would count as cut.
 *
 *  The element carries no padding or border, since the box is its own rect. */
export function textOverrun(el: HTMLElement): number {
	return (
		textOf(el).getBoundingClientRect().width - el.getBoundingClientRect().width
	);
}

function textOf(el: HTMLElement): Range {
	const contents = document.createRange();
	contents.selectNodeContents(el);

	return contents;
}

/** Whether any of its text is out of sight, past the edge of a part that cuts its
 *  own or on a line below the ones `el` shows. */
export function hidesText(el: HTMLElement): boolean {
	const parts = Array.from(el.querySelectorAll<HTMLElement>("*"));

	return (
		textOverrun(el) > 0 ||
		hasLineBelow(el) ||
		parts.some((part) => cutsText(part))
	);
}

/** Letters are often drawn taller than their line, so one line's box can start a
 *  little above the end of the line before it. */
function hasLineBelow(el: HTMLElement): boolean {
	const bottom = el.getBoundingClientRect().bottom;
	const lines = Array.from(textOf(el).getClientRects());

	return lines.some((line) => (line.top + line.bottom) / 2 > bottom);
}

function cutsText(part: HTMLElement): boolean {
	return (
		getComputedStyle(part).overflowX !== "visible" && textOverrun(part) > 0
	);
}
