import { parse } from "svelte/compiler";
import { descendants, lineOf } from "./markup-tree.js";

/** The elements that take a Svelte action. An attachment does the same work, and
 *  a component passes it through to its element, which it cannot do with one. */
export function actions(source: string): string[] {
	const { fragment } = parse(source, { modern: true });

	return descendants(fragment, "UseDirective").map(
		({ name, start }) =>
			`use:${String(name)} at line ${lineOf(source, { start: Number(start) })}`,
	);
}
