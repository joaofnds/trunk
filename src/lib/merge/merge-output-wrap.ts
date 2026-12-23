import { availableCharsFor, measureRowMetrics } from "../diff/row-metrics.js";

/** How many columns of `container`'s font fit across `area`, inside its
 *  padding. */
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
