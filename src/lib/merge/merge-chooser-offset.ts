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
