import { type AST, parse } from "svelte/compiler";
import { type Scope, scope, words } from "./class-strings.js";
import { elementsIn, lineOf } from "./markup-tree.js";

/** A tooltip stands beside its element's box, and an element drawn as its
 *  contents has none, so its tooltip opens in the window's corner. */
export function boxlessTooltips(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);

	return elementsIn(ast.fragment)
		.filter(
			(element) =>
				attributeOf(element, "data-tooltip") !== undefined &&
				classesOf(element, bindings).includes("contents"),
		)
		.map((element) => `<${element.name}> at line ${lineOf(source, element)}`);
}

function classesOf(element: AST.ElementLike, bindings: Scope): string[] {
	const named = attributeOf(element, "class");

	return named === undefined ? [] : words(named.value, bindings);
}

function attributeOf(
	{ attributes }: AST.ElementLike,
	name: string,
): AST.Attribute | undefined {
	return attributes.find(
		(attribute): attribute is AST.Attribute =>
			attribute.type === "Attribute" && attribute.name === name,
	);
}
