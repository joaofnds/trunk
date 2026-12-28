/** A Range measures the content as laid out, so a margin that slides the text
 *  leaves the answer alone. Not a canvas measure, because WebKit serializes a
 *  computed `font` as "". Not clientWidth, because it rounds to a whole pixel
 *  and text that fits would count as cut.
 *
 *  The element carries no padding or border, since the box is its own rect. */
export function textOverrun(el: HTMLElement): number {
	const laidOut = document.createRange();
	laidOut.selectNodeContents(el);
	return (
		laidOut.getBoundingClientRect().width - el.getBoundingClientRect().width
	);
}

/** Whether any of its text is out of sight, past the edge of a part that cuts its
 *  own or on a line below the ones `el` shows. */
export function hidesText(el: HTMLElement): boolean {
	const bottom = el.getBoundingClientRect().bottom;
	const parts = Array.from(el.querySelectorAll<HTMLElement>("*"));

	return (
		textOverrun(el) > 0 ||
		parts.some(
			(part) => part.getBoundingClientRect().top >= bottom || cutsText(part),
		)
	);
}

function cutsText(part: HTMLElement): boolean {
	return (
		getComputedStyle(part).overflowX !== "visible" && textOverrun(part) > 0
	);
}
