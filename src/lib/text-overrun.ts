/**
 * How far an element's laid-out content runs past the box that shows it, in px. A Range
 * measures the content as laid out, so a margin that slides the text leaves the answer
 * alone. Not a canvas measure, because WebKit serializes a computed `font` as "". Not
 * clientWidth, because it rounds to a whole pixel and text that fits would count as cut.
 *
 * The element carries no padding or border, since the box is its own rect.
 */
export function textOverrun(el: HTMLElement): number {
	const laidOut = document.createRange();
	laidOut.selectNodeContents(el);
	return (
		laidOut.getBoundingClientRect().width - el.getBoundingClientRect().width
	);
}
