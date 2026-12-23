import type { AST } from "svelte/compiler";
import { lineAt } from "./source-text.js";

export type Node = Record<string, unknown>;
const isNode = (value: unknown): value is Node =>
	typeof value === "object" && value !== null && "type" in value;

export function descendants(
	tree: unknown,
	type: string,
	found: Node[] = [],
): Node[] {
	if (Array.isArray(tree)) {
		for (const child of tree) descendants(child, type, found);
		return found;
	}
	if (!isNode(tree)) return found;

	if (tree.type === type) found.push(tree);
	for (const value of Object.values(tree)) descendants(value, type, found);
	return found;
}

const ELEMENTS = ["RegularElement", "Component", "SvelteElement"];
export const isElement = (node: Node): node is Node & AST.ElementLike =>
	ELEMENTS.includes(String(node.type));

/** The line of the source an element starts on, as a guard's message names it. */
export const lineOf = (source: string, element: { start: number }) =>
	lineAt(source, element.start);

export const isStatic = (
	value: AST.StyleDirective["value"],
): value is AST.Text[] =>
	Array.isArray(value) && value.every((chunk) => chunk.type === "Text");

export const elementsIn = (fragment: AST.Fragment) =>
	ELEMENTS.flatMap((type) => descendants(fragment, type))
		.filter(isElement)
		.sort((a, b) => a.start - b.start);
