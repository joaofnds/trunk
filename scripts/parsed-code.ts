import ts from "typescript";
import { descendants } from "../src/__tests__/helpers/markup-guards/markup-tree.js";
import { type Span, scriptsIn, templateOf } from "./frontend-sources.js";
import { blanked } from "./source-text.js";

export function parsedCode(sources: ReadonlyMap<string, string>) {
	return Array.from(sources).map(([path, source]) =>
		ts.createSourceFile(
			path,
			codeInPlace(path, { source }),
			ts.ScriptTarget.Latest,
			true,
			ts.ScriptKind.TS,
		),
	);
}

/** A component with everything but its code blanked, so each line of it keeps
 *  its number. */
function codeInPlace(
	path: string,
	{ source }: { readonly source: string },
): string {
	const template = templateOf(path, { source });
	if (template === null) return source;

	const handlers = descendants(template, "ArrowFunctionExpression").map(
		({ start, end }): Span => ({ start: Number(start), end: Number(end) }),
	);

	return [...scriptsIn(source), ...handlers].reduce(
		(code, { start, end }) =>
			`${code.slice(0, start)}${source.slice(start, end)};${code.slice(end + 1)}`,
		blanked(source),
	);
}

export function nodesIn(node: ts.Node): ts.Node[] {
	const nodes = [node];
	ts.forEachChild(node, (child) => {
		nodes.push(...nodesIn(child));
	});

	return nodes;
}

export function placeOf(node: ts.Node, file: ts.SourceFile): string {
	const start = file.getLineAndCharacterOfPosition(node.getStart());

	return `${file.fileName}:${start.line + 1}`;
}
