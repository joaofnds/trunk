import { type AST, parse } from "svelte/compiler";
import { scope, words } from "./class-strings.js";
import { descendants, isElement, lineOf } from "./markup-tree.js";

const STEP = /^text-(caption|small|callout|body|title|display)$/;
const LEADING = /^leading-/;

/** A `<textarea>` on a text step without a leading of its own. The step pairs
 *  the line height of a one-line label, and a field that wraps reads a
 *  unitless leading instead (docs/design-system.md, Tokens). */
export function textareasOnLabelLeading(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.instance, ast.module);
	return descendants(ast.fragment, "RegularElement")
		.filter(isElement)
		.filter((element) => element.name === "textarea")
		.filter(
			(element) =>
				!element.attributes.some(
					(a) => a.type === "StyleDirective" && a.name === "line-height",
				),
		)
		.filter((element) => {
			const classes = element.attributes
				.filter(
					(a): a is AST.Attribute =>
						a.type === "Attribute" && a.name === "class",
				)
				.flatMap((a) => (a.value === true ? [] : words(a.value, bindings)));
			return (
				classes.some((w) => STEP.test(w)) &&
				!classes.some((w) => LEADING.test(w))
			);
		})
		.map((element) => `<textarea> at line ${lineOf(source, element)}`);
}
