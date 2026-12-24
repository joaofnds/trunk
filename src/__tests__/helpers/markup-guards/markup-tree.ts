import type { AST } from "svelte/compiler";
import { lineAt } from "./source-text.js";

export type Node = Record<string, unknown>;
const isNode = (value: unknown): value is Node =>
	typeof value === "object" && value !== null && "type" in value;

export function descendants(tree: unknown, type: string): Node[] {
	if (Array.isArray(tree)) {
		return tree.flatMap((child) => descendants(child, type));
	}
	if (!isNode(tree)) return [];

	const within = Object.values(tree).flatMap((value) =>
		descendants(value, type),
	);

	return tree.type === type ? [tree, ...within] : within;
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
