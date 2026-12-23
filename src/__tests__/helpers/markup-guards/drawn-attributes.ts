import { readFileSync } from "node:fs";
import { parse } from "svelte/compiler";
import { scope } from "./class-strings.js";
import { elementsIn } from "./markup-tree.js";

/** Every attribute a component's markup writes, with the bindings its values
 *  read. */
export function drawnAttributes(file: string) {
	const ast = parse(readFileSync(file, "utf8"), { modern: true });

	return {
		attributes: elementsIn(ast.fragment).flatMap(
			(element) => element.attributes,
		),
		bindings: scope(ast.module, ast.instance),
	};
}
