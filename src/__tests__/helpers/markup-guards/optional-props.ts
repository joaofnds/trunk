import { basename, dirname, join } from "node:path/posix";
import { type AST, parse } from "svelte/compiler";
import { descendants, type Node } from "./markup-tree.js";

interface Drawing {
	readonly component: string;
	readonly given: ReadonlySet<string>;
	readonly spreads: boolean;
}

interface ComponentSource {
	readonly path: string;
	readonly ast: AST.Root;
}

/** Each optional prop of the components in `sources`, keyed by path, that
 *  every drawing of its component gives or that none does. The first is a prop
 *  the component needs, and its default hides a caller that forgets it. The
 *  second is one nobody uses. A component drawn with a spread is left out, since
 *  a spread can give any prop. */
export function needlessOptions(
	sources: ReadonlyMap<string, string>,
): string[] {
	const parsed = Array.from(sources).map(([path, source]) => ({
		path,
		ast: parse(source, { modern: true }),
	}));
	const paths = Array.from(sources.keys());
	const drawings = parsed.flatMap((source) => drawingsIn(source, paths));

	return parsed.flatMap(({ path, ast }) => {
		const drawn = drawings.filter(({ component }) => component === path);

		return optionalProps(ast).flatMap((prop) => judged(path, prop, drawn));
	});
}

function judged(
	component: string,
	prop: string,
	drawings: readonly Drawing[],
): string[] {
	if (drawings.length === 0 || drawings.some(({ spreads }) => spreads)) {
		return [];
	}

	const giving = drawings.filter(({ given }) => given.has(prop)).length;
	if (giving === 0) return [`${component} is never given ${prop}`];
	if (giving === drawings.length) {
		return [`${component} is always given ${prop}`];
	}

	return [];
}

function optionalProps(ast: AST.Root): string[] {
	return [...declaredProps(ast), ...inlineProps(ast)]
		.filter(({ optional }) => optional)
		.map(({ key }) => String((key as Node).name ?? (key as Node).value));
}

function declaredProps(ast: AST.Root): Node[] {
	const script = ast.instance?.content;

	return [
		...descendants(script, "TSInterfaceDeclaration")
			.filter(isProps)
			.flatMap(({ body }) => (body as { readonly body: Node[] }).body),
		...descendants(script, "TSTypeAliasDeclaration")
			.filter(isProps)
			.flatMap(({ typeAnnotation }) => ownMembers(typeAnnotation as Node)),
	];
}

function isProps({ id }: Node): boolean {
	return (id as Node).name === "Props";
}

/** The members a type spells out itself, on its own or beside the types it
 *  joins. */
function ownMembers(type: Node): Node[] {
	switch (type.type) {
		case "TSTypeLiteral":
			return type.members as Node[];
		case "TSIntersectionType":
			return (type.types as Node[]).flatMap(ownMembers);
		default:
			return [];
	}
}

/** The props of a component that types its `$props()` where it reads them. */
function inlineProps(ast: AST.Root): Node[] {
	return descendants(ast.instance?.content, "VariableDeclarator")
		.filter(({ init }) =>
			descendants(init, "Identifier").some(({ name }) => name === "$props"),
		)
		.flatMap(({ id }) =>
			descendants((id as Node).typeAnnotation, "TSTypeLiteral"),
		)
		.flatMap(({ members }) => members as Node[]);
}

function drawingsIn(
	{ path, ast }: ComponentSource,
	paths: readonly string[],
): Drawing[] {
	const imported = importedComponents(path, ast);

	return (
		descendants(ast.fragment, "Component") as unknown as AST.Component[]
	).flatMap((drawn) => {
		const component =
			imported.get(drawn.name) ?? onlyOneNamed(drawn.name, paths);
		if (component === undefined) return [];

		return {
			component,
			given: new Set([...attributesOf(drawn), ...contentsOf(drawn)]),
			spreads: drawn.attributes.some(({ type }) => type === "SpreadAttribute"),
		};
	});
}

function importedComponents(path: string, ast: AST.Root): Map<string, string> {
	const imports = [ast.module, ast.instance].flatMap((script) =>
		descendants(script?.content, "ImportDeclaration"),
	);

	return new Map(
		imports
			.map(({ source, specifiers }) => ({
				from: String((source as Node).value),
				specifiers: specifiers as readonly Node[],
			}))
			.filter(({ from }) => from.endsWith(".svelte"))
			.flatMap(({ from, specifiers }) =>
				specifiers.map((specifier): [string, string] => [
					String((specifier.local as Node).name),
					join(dirname(path), from),
				]),
			),
	);
}

function onlyOneNamed(
	name: string,
	paths: readonly string[],
): string | undefined {
	const named = paths.filter((path) => basename(path, ".svelte") === name);

	return named.length === 1 ? named[0] : undefined;
}

function attributesOf({ attributes }: AST.Component): string[] {
	return attributes.flatMap((attribute) =>
		"name" in attribute ? [attribute.name] : [],
	);
}

function contentsOf({ fragment }: AST.Component): string[] {
	return fragment.nodes
		.filter((node) => node.type !== "Comment")
		.filter((node) => node.type !== "Text" || node.data.trim() !== "")
		.map((node) =>
			node.type === "SnippetBlock" ? node.expression.name : "children",
		);
}
