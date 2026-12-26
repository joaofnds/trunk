import { dirname, join } from "node:path";
import type { AST } from "svelte/compiler";
import { lineAt } from "../../../../scripts/source-text.js";

export type Node = Record<string, unknown>;
export const isNode = (value: unknown): value is Node =>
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

/** The name each default import takes in a component, and what it names. */
export function defaultImportsIn(ast: AST.Root): [string, string][] {
	return [ast.module, ast.instance]
		.flatMap((script) => script?.content.body ?? [])
		.filter((statement) => statement.type === "ImportDeclaration")
		.flatMap(({ source, specifiers }) =>
			specifiers
				.filter(({ type }) => type === "ImportDefaultSpecifier")
				.map(({ local }): [string, string] => [
					local.name,
					String(source.value),
				]),
		);
}

/** The file behind each component that the one at `path` can draw. */
export function importedComponents(
	path: string,
	ast: AST.Root,
): Map<string, string> {
	return new Map(
		defaultImportsIn(ast)
			.filter(([, from]) => /^\..*\.svelte$/.test(from))
			.map(([name, from]) => [name, join(dirname(path), from)]),
	);
}

/** Where a component names the props it takes. */
export function propsTaken(ast: AST.Root): Node[] {
	return descendants(ast.instance?.content, "VariableDeclarator").filter(
		({ init }) =>
			descendants(init, "Identifier").some(({ name }) => name === "$props"),
	);
}
