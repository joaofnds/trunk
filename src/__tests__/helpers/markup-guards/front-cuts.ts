import { type AST, parse } from "svelte/compiler";
import { scope } from "./class-strings.js";
import { DECLARATION, RULE } from "./css-rules.js";
import { DrawnElement } from "./drawn-elements.js";
import { elementsIn, lineOf } from "./markup-tree.js";

const CUT_FRONT = "cut-front";

/** The rules that turn text around to cut it at its start, outside the one
 *  class that does it without WebKit drawing the ellipsis over the letters. */
export function strayFrontCuts(css: string): string[] {
	return Array.from(css.matchAll(RULE))
		.filter(([, , body]) => turnsAround(body))
		.map(([, selectors]) => selectors.trim())
		.filter((selectors) => selectors !== `.${CUT_FRONT}`);
}

/** The elements that bring that ellipsis back, by turning their text around in
 *  markup or by isolating the text of a `cut-front` in an element. */
export function isolatedFrontCuts(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);

	return elementsIn(ast.fragment).flatMap((node) => {
		const element = new DrawnElement({
			node,
			bindings,
			line: lineOf(source, node),
		});
		if (element.texts("dir").includes("rtl")) {
			return [element.offence("dir=rtl")];
		}

		return element.classes.includes(CUT_FRONT) && isolates(node)
			? [element.offence(CUT_FRONT, "around <bdi>")]
			: [];
	});
}

const turnsAround = (body: string) =>
	Array.from(body.matchAll(DECLARATION)).some(
		([, property, value]) => property === "direction" && value.trim() === "rtl",
	);

const isolates = (node: AST.ElementLike) =>
	elementsIn(node.fragment).some((within) => within.name === "bdi");
