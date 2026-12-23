import { words } from "./class-strings.js";
import { drawnAttributes } from "./drawn-attributes.js";

/** Every class a component writes that fades a disabled control. A control
 *  the state does not offer greys, as `Button`, `TextField` and `Switch` do,
 *  because a faded accent reads as another color rather than as unavailable. */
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
