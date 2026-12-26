import { parse } from "svelte/compiler";
import { descendants, isNode, lineOf } from "./markup-tree.js";

const CHANGES: readonly [type: string, target: string][] = [
	["AssignmentExpression", "left"],
	["UpdateExpression", "argument"],
	["BindDirective", "expression"],
];

/** Where each pattern keeps the names it takes. A member has none, since
 *  assigning to a field leaves the variable holding the same object. */
const PARTS = new Map([
	["ObjectPattern", "properties"],
	["Property", "value"],
	["ArrayPattern", "elements"],
	["AssignmentPattern", "left"],
	["RestElement", "argument"],
]);

/** The `let`s a component never assigns. Biome's useConst skips components,
 *  because their markup can assign what the script declares. */
export function unchangedLets(source: string): string[] {
	const ast = parse(source, { modern: true });
	const changed = new Set(
		CHANGES.flatMap(([type, target]) =>
			descendants(ast, type).flatMap((change) => namesIn(change[target])),
		),
	);

	return descendants(ast, "VariableDeclaration")
		.filter(({ kind }) => kind === "let")
		.flatMap((declaration) =>
			descendants(declaration.declarations, "VariableDeclarator"),
		)
		.filter(({ init, id }) => init !== null && !isBindable(id))
		.map(({ id, start }) => ({
			names: namesIn(id),
			line: lineOf(source, { start: Number(start) }),
		}))
		.filter(({ names }) => !names.some((name) => changed.has(name)))
		.map(({ names, line }) => `${line}: let ${names.join(", ")}`);
}

function namesIn(pattern: unknown): string[] {
	if (Array.isArray(pattern)) return pattern.flatMap(namesIn);

	if (!isNode(pattern)) return [];

	if (pattern.type === "Identifier") return [String(pattern.name)];

	const part = PARTS.get(String(pattern.type));
	return part === undefined ? [] : namesIn(pattern[part]);
}

function isBindable(pattern: unknown): boolean {
	return descendants(pattern, "Identifier").some(
		({ name }) => name === "$bindable",
	);
}
