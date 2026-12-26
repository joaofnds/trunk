import { parse } from "svelte/compiler";
import { elementsIn, lineOf } from "./markup-tree.js";

/** A component's `title` is its own prop, often a heading. The controls in
 *  `src/lib/ui/` refuse one in their types. */
export function nativeTitles(source: string): string[] {
	return elementsIn(parse(source, { modern: true }).fragment)
		.filter(
			({ type, attributes }) =>
				type !== "Component" &&
				attributes.some(
					(attribute) =>
						attribute.type === "Attribute" && attribute.name === "title",
				),
		)
		.map((element) => `<${element.name}> at line ${lineOf(source, element)}`);
}
