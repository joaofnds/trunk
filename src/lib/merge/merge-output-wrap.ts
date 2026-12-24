import { availableCharsFor, measureRowMetrics } from "../row-metrics.js";

export function columnsAcross({
	area,
	container,
}: {
	readonly area: HTMLElement;
	readonly container: HTMLElement;
}): number {
	const style = getComputedStyle(area);
	const padding =
		Number.parseFloat(style.paddingLeft) +
		Number.parseFloat(style.paddingRight);

	return availableCharsFor(
		{ paneWidthPx: area.clientWidth, gutterChars: 0, paddingPx: padding },
		measureRowMetrics(container),
	);
}
