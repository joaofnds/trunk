import { parse } from "svelte/compiler";
import { scope, words } from "./class-strings.js";
import { elementsIn } from "./markup-tree.js";

export function drawnAttributes(source: string) {
	const ast = parse(source, { modern: true });

	return {
		attributes: elementsIn(ast.fragment).flatMap(
			(element) => element.attributes,
		),
		bindings: scope(ast.module, ast.instance),
	};
}

/** Every class the markup can give an element, by attribute or directive. */
export function drawnClasses(source: string): string[] {
	const { attributes, bindings } = drawnAttributes(source);

	return attributes.flatMap((attribute) => {
		if (attribute.type === "ClassDirective") return [attribute.name];

		if (attribute.type !== "Attribute" || attribute.name !== "class") return [];

		return words(attribute.value, bindings);
	});
}
