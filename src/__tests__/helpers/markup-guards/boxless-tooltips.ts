import { drawnElements } from "./drawn-elements.js";

/** A tooltip stands beside its element's box, and an element drawn as its
 *  contents has none, so its tooltip opens in the window's corner. */
export function boxlessTooltips(source: string): string[] {
	return drawnElements(source)
		.filter((element) => element.has("data-tooltip"))
		.filter((element) => element.classes.includes("contents"))
		.map((element) => element.offence());
}
