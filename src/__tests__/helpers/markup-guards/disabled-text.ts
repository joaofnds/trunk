import { type AST, parse } from "svelte/compiler";
import { scope, texts, words } from "./class-strings.js";
import { elementsIn, lineOf } from "./markup-tree.js";

const DISABLED_TEXT = "text-text-disabled";

export function disabledText(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const classWords = ({ attributes }: AST.ElementLike) =>
		attributes.flatMap((attribute) => {
			if (attribute.type === "ClassDirective") return [attribute.name];

			return attribute.type === "Attribute" && attribute.name === "class"
				? words(attribute.value, bindings)
				: [];
		});
	const isHidden = ({ attributes }: AST.ElementLike) =>
		attributes.some(
			(attribute) =>
				attribute.type === "Attribute" &&
				attribute.name === "aria-hidden" &&
				texts(attribute.value, bindings).every((text) => text === "true"),
		);

	return elementsIn(ast.fragment)
		.filter((element) => classWords(element).includes(DISABLED_TEXT))
		.filter((element) => !isHidden(element))
		.map((element) => `<${element.name}> at line ${lineOf(source, element)}`);
}
