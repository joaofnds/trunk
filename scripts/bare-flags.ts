import ts from "typescript";
import { descendants } from "../src/__tests__/helpers/markup-guards/markup-tree.js";
import { type Span, scriptsIn, templateOf } from "./frontend-sources.js";
import { blanked } from "./source-text.js";

type Call = ts.CallExpression | ts.NewExpression;

/** The place of each boolean parameter, by the name of the function. */
type FlagPlaces = ReadonlyMap<string, ReadonlySet<number>>;

const NAMELESS = "";
/** The name of a function that sets the one value it takes says what it is. */
const SETTER = /^#?set[A-Z]/;
const LITERALS = [ts.SyntaxKind.TrueKeyword, ts.SyntaxKind.FalseKeyword];

/** A bare `true` or `false` tells its reader nothing. A constant, a field or a
 *  function for each choice says what it stands for. */
export function bareFlags(sources: ReadonlyMap<string, string>): string[] {
	const files = Array.from(sources).map(([path, source]) =>
		ts.createSourceFile(
			path,
			codeInPlace(path, { source }),
			ts.ScriptTarget.Latest,
			true,
			ts.ScriptKind.TS,
		),
	);
	const flags = flagPlaces(files);

	return files.flatMap((file) =>
		nodesIn(file)
			.filter(isCall)
			.filter((call) => handsABareFlag(call, flags))
			.map(
				(call) => `${file.fileName}:${lineOf(call, file)}: ${call.getText()}`,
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

function flagPlaces(files: readonly ts.SourceFile[]): FlagPlaces {
	const places = new Map<string, Set<number>>();
	for (const declared of files.flatMap(nodesIn).filter(ts.isParameter)) {
		if (!isFlag(declared)) continue;

		const name = nameOf(declared.parent);
		const known = places.get(name) ?? new Set();
		known.add(declared.parent.parameters.indexOf(declared));
		places.set(name, known);
	}

	return places;
}

function isFlag({ type, initializer }: ts.ParameterDeclaration): boolean {
	return (
		type?.kind === ts.SyntaxKind.BooleanKeyword ||
		(initializer !== undefined && LITERALS.includes(initializer.kind))
	);
}

/** A function without a name of its own goes by that of the constant or the
 *  field that holds it. */
function nameOf(declared: ts.SignatureDeclaration): string {
	if (ts.isConstructorDeclaration(declared)) {
		return declared.parent.name?.getText() ?? NAMELESS;
	}

	if (declared.name) return declared.name.getText();

	const holder = declared.parent;
	const isHeld =
		ts.isVariableDeclaration(holder) ||
		ts.isPropertyDeclaration(holder) ||
		ts.isPropertySignature(holder) ||
		ts.isPropertyAssignment(holder);

	return isHeld ? holder.name.getText() : NAMELESS;
}

function handsABareFlag(call: Call, flags: FlagPlaces): boolean {
	const name = calledName(call.expression);
	const places = flags.get(name);
	const given = call.arguments ?? [];
	if (places === undefined || (given.length === 1 && SETTER.test(name))) {
		return false;
	}

	return given.some(
		({ kind }, place) => LITERALS.includes(kind) && places.has(place),
	);
}

function calledName(called: ts.Expression): string {
	return ts.isPropertyAccessExpression(called)
		? called.name.getText()
		: called.getText();
}

function isCall(node: ts.Node): node is Call {
	return ts.isCallExpression(node) || ts.isNewExpression(node);
}

function nodesIn(node: ts.Node): ts.Node[] {
	const nodes = [node];
	ts.forEachChild(node, (child) => {
		nodes.push(...nodesIn(child));
	});

	return nodes;
}

function lineOf(node: ts.Node, file: ts.SourceFile): number {
	return file.getLineAndCharacterOfPosition(node.getStart()).line + 1;
}
