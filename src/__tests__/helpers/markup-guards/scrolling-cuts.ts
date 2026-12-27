import { type AST, parse } from "svelte/compiler";
import { scope } from "./class-strings.js";
import { RULE } from "./css-rules.js";
import { DrawnElement } from "./drawn-elements.js";
import { elementsIn, lineOf } from "./markup-tree.js";

const SELECTABLE = ["data-prose", "data-code-line"];
const HIDES = /(?:^|[\s;])overflow(?:-[xy])?\s*:\s*hidden/;
const HIDING_UTILITY = /(?:^|:)overflow-(?:[xy]-)?hidden$/;
const LAST_COMPOUND = /[^\s>+~]+$/;

/** The boxes that cut text a user can select and are still scroll containers. A
 *  selection extended past the cut scrolls a hidden box, which draws no bar to
 *  bring the text back, where a clipped one holds still. */
export function scrollingCuts(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const hiding = hidingClasses(
		ast.css ? source.slice(ast.css.content.start, ast.css.content.end) : "",
	);
	const drawn = (node: AST.ElementLike) =>
		new DrawnElement({ node, bindings, line: lineOf(source, node) });
	const selectable = (node: AST.ElementLike) =>
		SELECTABLE.some((name) => drawn(node).has(name));

	const around = elementsIn(ast.fragment).flatMap((node) => {
		const within = elementsIn(node.fragment);
		if (selectable(node)) return [node, ...within];

		return within.some(selectable) ? [node] : [];
	});

	return Array.from(new Set(around)).flatMap((node) => {
		const element = drawn(node);
		const cut = element.classes.find(
			(word) => HIDING_UTILITY.test(word) || hiding.has(word),
		);

		return cut ? [element.offence(cut)] : [];
	});
}

function hidingClasses(css: string): Set<string> {
	const hiding = Array.from(css.matchAll(RULE))
		.filter(([, , body]) => HIDES.test(body))
		.flatMap(([, selector]) => selector.split(","))
		.map((selector) => LAST_COMPOUND.exec(selector.trim())?.[0] ?? "");

	return new Set(
		hiding.flatMap((compound) =>
			Array.from(compound.matchAll(/\.([\w-]+)/g), ([, name]) => name),
		),
	);
}
