import { type AST, parse } from "svelte/compiler";
import { descendants, lineOf } from "./markup-tree.js";

const WHOLE_PAGE = ["SvelteWindow", "SvelteDocument", "SvelteBody"];
const PRESS = /^on(?:pointerdown|mousedown|click)(?:capture)?$/;

type PageListener = AST.SvelteWindow | AST.SvelteDocument | AST.SvelteBody;

/** A press heard anywhere on the page, which is how a surface closes itself on
 *  a press outside it when it does not use `dismissible`. */
export function windowPresses(source: string): string[] {
	const { fragment } = parse(source, { modern: true });
	return WHOLE_PAGE.flatMap((type) => descendants(fragment, type))
		.map((node) => node as unknown as PageListener)
		.filter(({ attributes }) =>
			attributes.some(
				(attribute) =>
					attribute.type === "Attribute" && PRESS.test(attribute.name),
			),
		)
		.map((element) => `<${element.name}> at line ${lineOf(source, element)}`);
}
