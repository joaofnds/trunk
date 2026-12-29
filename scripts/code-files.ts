import type { AST } from "svelte/compiler";
import ts from "typescript";
import { descendants } from "../src/__tests__/helpers/markup-guards/markup-tree.js";
import { type Span, scriptsIn, templateOf } from "./frontend-sources.js";
import { blanked } from "./source-text.js";

/** A file of TypeScript, read and parsed once for every rule that asks about it. */
export interface CodeFile {
	readonly path: string;
	readonly source: string;
	/** What a component draws, and null for a file that is no component. */
	readonly template: AST.Fragment | null;
	readonly code: ts.SourceFile;
	readonly nodes: readonly ts.Node[];
}

export function codeFile(
	path: string,
	{ source }: { readonly source: string },
): CodeFile {
	const template = templateOf(path, { source });
	const code = ts.createSourceFile(
		path,
		template ? codeInPlace(source, template) : source,
		ts.ScriptTarget.Latest,
		true,
		ts.ScriptKind.TS,
	);

	return { path, source, template, code, nodes: nodesIn(code) };
}

/** A component with everything but its code blanked, so each line of it keeps
 *  its number. */
function codeInPlace(source: string, template: AST.Fragment): string {
	return [...scriptsIn(source), ...handlersIn(template)].reduce(
		(code, { start, end }) =>
			`${code.slice(0, start)}${source.slice(start, end)};${code.slice(end + 1)}`,
		blanked(source),
	);
}

/** A handler written inside another is part of that one's code. */
function handlersIn(template: AST.Fragment): Span[] {
	const handlers = descendants(template, "ArrowFunctionExpression").map(
		({ start, end }): Span => ({ start: Number(start), end: Number(end) }),
	);

	return handlers.filter(
		({ start, end }) =>
			!handlers.some((outer) => outer.start < start && end <= outer.end),
	);
}

export function nodesIn(root: ts.Node): ts.Node[] {
	const nodes: ts.Node[] = [];
	const visit = (node: ts.Node) => {
		nodes.push(node);
		ts.forEachChild(node, visit);
	};
	visit(root);

	return nodes;
}

export function placeOf(node: ts.Node, file: ts.SourceFile): string {
	const start = file.getLineAndCharacterOfPosition(node.getStart());

	return `${file.fileName}:${start.line + 1}`;
}
