import { type DrawnElement, drawnElements } from "./drawn-elements.js";

/** A tooltip that says what its element already shows is worth its place only
 *  while the element cuts it. */
export function repeatingTooltips(source: string): string[] {
	return drawnElements(source)
		.filter((element) => !element.has("data-tooltip-shows"))
		.filter(repeatsItself)
		.map((element) => element.offence());
}

function repeatsItself(element: DrawnElement): boolean {
	const tooltip =
		element.expression("data-tooltip") ?? element.expression("tooltip");

	return tooltip !== undefined && element.writtenExpressions.includes(tooltip);
}
