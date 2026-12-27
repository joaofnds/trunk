import { type AST, parse } from "svelte/compiler";
import { scope, texts } from "./class-strings.js";
import { elementsIn } from "./markup-tree.js";

const LISTS = new Set(["listbox", "tree"]);

/** The calls that focus a list and let the browser scroll it into view. A list
 *  taller than its pane then jumps under the pointer that pressed a row, and the
 *  press lands on another. */
export function scrollingListFocus(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const isList = ({ attributes }: AST.ElementLike) =>
		attributes.some(
			(attribute) =>
				attribute.type === "Attribute" &&
				attribute.name === "role" &&
				texts(attribute.value, bindings).some((role) => LISTS.has(role)),
		);
	const names = elementsIn(ast.fragment).filter(isList).flatMap(boundNames);

	return names.flatMap((name) =>
		Array.from(
			source.matchAll(new RegExp(`\\b${name}\\??\\.focus\\(\\)`, "g")),
			([call]) => call,
		),
	);
}

function boundNames({ attributes }: AST.ElementLike): string[] {
	return attributes
		.filter((attribute) => attribute.type === "BindDirective")
		.filter(({ name }) => name === "this")
		.flatMap(({ expression }) =>
			expression.type === "Identifier" ? [expression.name] : [],
		);
}
