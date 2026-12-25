import { words } from "./class-strings.js";
import { drawnAttributes } from "./drawn-attributes.js";

export function disabledFades(file: string): string[] {
	const { attributes, bindings } = drawnAttributes(file);
	return attributes
		.filter((attribute) => attribute.type === "Attribute")
		.filter((attribute) => attribute.name === "class")
		.flatMap((attribute) => words(attribute.value, bindings))
		.filter((word) =>
			/(?:^|:)(?:[a-z-]*-)?disabled:(?:.*:)?opacity-/.test(word),
		);
}
