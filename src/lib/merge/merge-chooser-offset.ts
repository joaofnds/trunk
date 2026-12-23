/** Where the choices for a seam sit from the top of the output: centered on
 *  the seam, and held inside the output when the seam scrolls out of it.
 *  `inset` is the space above the text's first line. */
export function chooserOffset(pane: {
	seamTop: number;
	scrollTop: number;
	inset: number;
	height: number;
	paneHeight: number;
}): number {
	const centered = pane.seamTop + pane.inset - pane.scrollTop - pane.height / 2;

	return Math.max(0, Math.min(centered, pane.paneHeight - pane.height));
}
