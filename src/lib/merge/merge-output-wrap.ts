import { availableCharsFor, measureRowMetrics } from "../row-metrics.js";

export function columnsAcross(
	area: HTMLElement,
	container: HTMLElement,
): number {
	const style = getComputedStyle(area);
	const padding =
		Number.parseFloat(style.paddingLeft) +
		Number.parseFloat(style.paddingRight);

	return availableCharsFor(
		area.clientWidth,
		0,
		padding,
		measureRowMetrics(container),
	);
}
