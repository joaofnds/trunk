import { type DrawnElement, drawnElements } from "./drawn-elements.js";

const STEP = /^text-(caption|small|callout|body|title|display)$/;
const LEADING = /^leading-/;

/** A `<textarea>` on a text step without a leading of its own. The step pairs
 *  the line height of a one-line label, and a field that wraps reads a
 *  unitless leading instead (docs/design-system.md, Tokens). */
export function textareasOnLabelLeading(source: string): string[] {
	return drawnElements(source)
		.filter((element) => element.name === "textarea")
		.filter((element) => element.classWords.some((word) => STEP.test(word)))
		.filter((element) => !setsItsLeading(element))
		.map((element) => element.offence());
}

function setsItsLeading(element: DrawnElement): boolean {
	return (
		element.classWords.some((word) => LEADING.test(word)) ||
		element.styleDirectives.some(({ name }) => name === "line-height")
	);
}
