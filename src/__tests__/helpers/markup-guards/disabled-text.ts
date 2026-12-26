import { type DrawnElement, drawnElements } from "./drawn-elements.js";

const DISABLED_TEXT = "text-text-disabled";

export function disabledText(source: string): string[] {
	return drawnElements(source)
		.filter((element) => element.classes.includes(DISABLED_TEXT))
		.filter((element) => !isHidden(element))
		.map((element) => element.offence());
}

function isHidden(element: DrawnElement): boolean {
	return (
		element.has("aria-hidden") &&
		element.texts("aria-hidden").every((text) => text === "true")
	);
}
