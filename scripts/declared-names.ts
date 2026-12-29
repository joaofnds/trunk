import ts from "typescript";
import {
	descendants,
	isNode,
	type Node,
} from "../src/__tests__/helpers/markup-guards/markup-tree.js";
import { codeOf, templateOf } from "./frontend-sources.js";

export interface DeclaredName {
	readonly name: string;
	/** Infinite for a name that other files can use. */
	readonly lines: number;
	readonly isCaught: boolean;
}

export function declaredNames(
	path: string,
	{ source }: { readonly source: string },
): DeclaredName[] {
	return [
		...namesInCode(codeOf(path, { source })),
		...namesInTemplate(path, { source }),
	];
}

function namesInCode(code: string): DeclaredName[] {
	const file = ts.createSourceFile(
		"names.ts",
		code,
		ts.ScriptTarget.Latest,
		true,
	);

	return namesIn(file, file);
}

function namesIn(node: ts.Node, file: ts.SourceFile): DeclaredName[] {
	const names: DeclaredName[] = [];
	if (isDeclaration(node) && ts.isIdentifier(node.name)) {
		names.push({
			name: node.name.text,
			lines: linesOf(node, file),
			isCaught: ts.isCatchClause(node.parent),
		});
	}

	ts.forEachChild(node, (child) => {
		names.push(...namesIn(child, file));
	});

	return names;
}

type Local =
	| ts.VariableDeclaration
	| ts.ParameterDeclaration
	| ts.BindingElement;

type Declaration =
	| Local
	| ts.FunctionDeclaration
	| ts.PropertyDeclaration
	| ts.PropertySignature
	| ts.MethodDeclaration
	| ts.MethodSignature
	| ts.AccessorDeclaration;

function isDeclaration(
	node: ts.Node,
): node is Declaration & { readonly name: ts.Node } {
	return (
		isLocal(node) ||
		(ts.isFunctionDeclaration(node) && node.name !== undefined) ||
		ts.isPropertyDeclaration(node) ||
		ts.isPropertySignature(node) ||
		ts.isMethodDeclaration(node) ||
		ts.isMethodSignature(node) ||
		ts.isAccessor(node)
	);
}

function isLocal(node: ts.Node): node is Local {
	return (
		ts.isVariableDeclaration(node) ||
		ts.isParameter(node) ||
		ts.isBindingElement(node)
	);
}

function linesOf(declaration: Declaration, file: ts.SourceFile): number {
	if (!isLocal(declaration)) return Number.POSITIVE_INFINITY;

	const lineAt = (position: number) =>
		file.getLineAndCharacterOfPosition(position).line;

	return (
		lineAt(scopeOf(declaration).end) - lineAt(declaration.getStart(file)) + 1
	);
}

function scopeOf(declaration: ts.Node): ts.Node {
	const parent = declaration.parent;
	const isScope =
		ts.isBlock(parent) ||
		ts.isSourceFile(parent) ||
		ts.isIterationStatement(parent, false) ||
		ts.isCaseOrDefaultClause(parent) ||
		ts.isCatchClause(parent) ||
		ts.isFunctionLike(parent);

	return isScope ? parent : scopeOf(parent);
}

function namesInTemplate(
	path: string,
	{ source }: { readonly source: string },
): DeclaredName[] {
	const template = templateOf(path, { source });
	const textOf = ({ start, end }: Node) =>
		source.slice(Number(start), Number(end));
	const lists = descendants(template, "EachBlock").map((block) => ({
		block,
		bound: [block.context].filter(isNode).map(textOf).concat(indexOf(block)),
	}));
	const snippets = descendants(template, "SnippetBlock").map((block) => ({
		block,
		bound: [block.parameters].flat().filter(isNode).map(textOf),
	}));
	const code = ["ArrowFunctionExpression", "ConstTag"]
		.flatMap((type) => descendants(template, type))
		.map((node) => textOf(node).replace(/^\{@(.*)\}$/s, "$1"));

	const inBlocks = [...lists, ...snippets].flatMap(({ block, bound }) => {
		const lines = textOf(block).split("\n").length;

		return namesInCode(`(${bound.join()}) => 0`).map((found) => ({
			...found,
			lines,
		}));
	});

	return [...inBlocks, ...code.flatMap(namesInCode)];
}

function indexOf(block: Node): string[] {
	return typeof block.index === "string" ? [block.index] : [];
}
