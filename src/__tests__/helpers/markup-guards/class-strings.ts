import type { AST } from "svelte/compiler";

type Expression = AST.ExpressionTag["expression"];
type ExpressionOf<T extends Expression["type"]> = Extract<
	Expression,
	{ readonly type: T }
>;
type Statement = AST.Script["content"]["body"][number];
/** The component's own `const` bindings, so a class string a primitive keeps
 *  in its script is read where the markup spreads it. */
export type Scope = Map<string, Expression>;
export const OPAQUE = "\u0000";
const PATTERNS = new Set([
	"ObjectPattern",
	"ArrayPattern",
	"RestElement",
	"AssignmentPattern",
]);
const isExpression = (node: { type: string }): node is Expression =>
	!PATTERNS.has(node.type);

export function scope(...scripts: readonly (AST.Script | null)[]): Scope {
	const bindings: Scope = new Map();
	const statements: Statement[] = scripts.flatMap(
		(script) => script?.content.body ?? [],
	);
	for (const statement of statements) {
		const declaration =
			statement.type === "ExportNamedDeclaration"
				? statement.declaration
				: statement;
		if (declaration?.type !== "VariableDeclaration") continue;
		if (declaration.kind !== "const") continue;
		for (const { id, init } of declaration.declarations) {
			if (id.type === "Identifier" && init) bindings.set(id.name, init);
		}
	}
	return bindings;
}

/** Every string an attribute's expression can evaluate to, or null when the
 *  value is computed, a call or a binding the scope lacks, and the static text
 *  around it is all a reader can check. A lookup into a const object yields
 *  every value it holds, since which one the markup picks is a runtime matter. */
export function literals(node: Expression, bindings: Scope): string[] | null {
	const of = (child: Expression) => literals(child, bindings) ?? [OPAQUE];
	switch (node.type) {
		case "Literal":
			return [typeof node.value === "string" ? node.value : ""];
		case "TemplateLiteral":
			return templateTexts(node, of);
		case "BinaryExpression":
			return node.operator === "+" && node.left.type !== "PrivateIdentifier"
				? product(of(node.left), of(node.right))
				: null;
		case "ConditionalExpression":
			return [...of(node.consequent), ...of(node.alternate)];
		case "LogicalExpression":
			return node.operator === "&&"
				? [...of(node.right), ""]
				: [...of(node.left), ...of(node.right)];
		case "ArrayExpression":
			return node.elements.flatMap((element) =>
				element && element.type !== "SpreadElement" ? of(element) : [OPAQUE],
			);
		case "ObjectExpression":
			return node.properties.map(keyText);
		case "Identifier": {
			if (node.name === "undefined") return [""];

			const bound = bindings.get(node.name);
			return bound ? literals(bound, bindings) : null;
		}
		case "MemberExpression":
			return node.object.type === "Identifier"
				? heldTexts(bindings.get(node.object.name), of)
				: null;
		default:
			return null;
	}
}

type TextsOf = (node: Expression) => readonly string[];

function templateTexts(
	{ quasis, expressions }: ExpressionOf<"TemplateLiteral">,
	of: TextsOf,
): string[] {
	return quasis.reduce(
		(written, quasi, i) => {
			const longer = written.map((text) => text + (quasi.value.cooked ?? ""));
			return i < expressions.length
				? product(longer, of(expressions[i]))
				: longer;
		},
		[""],
	);
}

function keyText(
	property: ExpressionOf<"ObjectExpression">["properties"][number],
): string {
	if (property.type !== "Property" || property.computed) return OPAQUE;

	const { key } = property;
	if (key.type === "Identifier") return key.name;
	return key.type === "Literal" ? String(key.value) : OPAQUE;
}

function heldTexts(
	object: Expression | undefined,
	of: TextsOf,
): string[] | null {
	if (object?.type !== "ObjectExpression") return null;

	return object.properties.flatMap((property) =>
		property.type === "Property" && isExpression(property.value)
			? of(property.value)
			: [OPAQUE],
	);
}

function product(
	prefixes: readonly string[],
	options: readonly string[],
): string[] {
	const combined = prefixes.flatMap((p) => options.map((o) => p + o));
	if (combined.length > 512) {
		throw new Error("class expression too wide to enumerate");
	}
	return combined;
}

type Chunks = AST.Attribute["value"];
/** Every whole string an attribute can render. A string holding OPAQUE has a
 *  part the parser cannot see past. */
export function texts(value: Chunks, bindings: Scope): string[] {
	if (value === true) return [""];
	let acc = [""];
	for (const chunk of Array.isArray(value) ? value : [value]) {
		const options =
			chunk.type === "Text"
				? [chunk.data]
				: (literals(chunk.expression, bindings) ?? [OPAQUE]);
		acc = product(acc, options);
	}
	return acc;
}

/** The words an attribute can render, a `class` or a `role`. A word holding
 *  OPAQUE has a part the parser cannot see past, and its static prefix is all
 *  that is known of it. */
export function words(value: Chunks, bindings: Scope): string[] {
	return Array.from(
		new Set(
			texts(value, bindings)
				.flatMap((s) => s.split(/\s+/))
				.filter(Boolean),
		),
	);
}

export const UNREAD = "{…}";
