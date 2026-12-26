import { parse } from "svelte/compiler";
import { type Node, propsTaken } from "./markup-tree.js";

/** The props a control takes by name, in order. `children` is what it holds
 *  rather than an option, and a rest element names nothing. */
export function optionsTaken(source: string): string[] {
	return propsTaken(parse(source, { modern: true }))
		.flatMap(
			({ id }) => (id as { readonly properties?: Node[] }).properties ?? [],
		)
		.filter(({ type }) => type === "Property")
		.map(({ key }) => String((key as Node).name ?? (key as Node).value))
		.filter((name) => name !== "children");
}

/** The row of the design system's table whose first cell names a control. */
export function rowOf(control: string, document: string): string | undefined {
	return document
		.split("\n")
		.find(
			(line) =>
				line.startsWith("|") && line.split("|")[1].includes(`\`${control}\``),
		);
}

/** The options a row leaves unsaid. It names one as code, `size`,
 *  `tabindex={-1}` or `bind:ref`. */
export function unsaid(options: readonly string[], row: string): string[] {
	return options.filter(
		(name) => !new RegExp(`\`(?:bind:)?${name}[\`=]`).test(row),
	);
}
