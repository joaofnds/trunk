import { words } from "./class-strings.js";
import { drawnAttributes } from "./drawn-attributes.js";

const NOTHING_LEFT_TO_SET =
	/^(?:[mp][trblxyse]?-0|border-(?:0|none)|list-none)$/;

/** Classes that set what Tailwind's reset has already set on every element:
 *  no margin, no padding, no border, and no marker on a list. */
export function resetRepeats(file: string): string[] {
	const { attributes, bindings } = drawnAttributes(file);
	return attributes
		.filter((attribute) => attribute.type === "Attribute")
		.filter((attribute) => attribute.name === "class")
		.flatMap((attribute) => words(attribute.value, bindings))
		.filter((word) => NOTHING_LEFT_TO_SET.test(word));
}
