import ts from "typescript";
import { nodesIn, parsedCode, placeOf } from "./parsed-code.js";

const STEPS = new Set([
	"every",
	"filter",
	"find",
	"findIndex",
	"findLast",
	"flatMap",
	"from",
	"map",
	"reduce",
	"some",
	"sort",
	"toSorted",
]);

const CHANGING = new Set([
	"add",
	"clear",
	"delete",
	"pop",
	"push",
	"set",
	"shift",
	"splice",
	"unshift",
]);

const STEPPING = new Set([
	ts.SyntaxKind.PlusPlusToken,
	ts.SyntaxKind.MinusMinusToken,
]);

/** A chain transforms values, and a loop takes the effects. An error thrown
 *  to the `catch` of its own `try` is a jump, which an `if` says plainly. */
export function misusedSteps(sources: ReadonlyMap<string, string>): string[] {
	return parsedCode(sources).flatMap((file) =>
		nodesIn(file).flatMap((node) =>
			misusesOf(node).map((misuse) => `${placeOf(node, file)}: ${misuse}`),
		),
	);
}

function misusesOf(node: ts.Node): string[] {
	if (ts.isTryStatement(node)) return thrownToItself(node);

	if (!ts.isCallExpression(node)) return [];

	const called = node.expression;
	if (!ts.isPropertyAccessExpression(called)) return [];

	const step = called.name.text;
	if (step === "forEach") return ["forEach is a loop"];

	if (!STEPS.has(step)) return [];

	return node.arguments
		.filter(isWrittenFunction)
		.flatMap((given) => changedOutside(given))
		.map((name) => `${step} changes ${name}`);
}

function thrownToItself(attempt: ts.TryStatement): string[] {
	if (attempt.catchClause === undefined) return [];

	return ownNodesIn(attempt.tryBlock).some(ts.isThrowStatement)
		? ["throws to its own catch"]
		: [];
}

/** The nodes under this one that run when it does, in no `try` of their own. */
function ownNodesIn(node: ts.Node): ts.Node[] {
	const nodes: ts.Node[] = [];
	ts.forEachChild(node, (child) => {
		if (ts.isFunctionLike(child) || ts.isTryStatement(child)) return;

		nodes.push(child, ...ownNodesIn(child));
	});

	return nodes;
}

type WrittenFunction = ts.ArrowFunction | ts.FunctionExpression;

function isWrittenFunction(node: ts.Node): node is WrittenFunction {
	return ts.isArrowFunction(node) || ts.isFunctionExpression(node);
}

function changedOutside(step: WrittenFunction): string[] {
	const nodes = nodesIn(step);
	const own = new Set(
		nodes
			.filter((node) => ts.isBindingElement(node) || isDeclared(node))
			.map((node) => node.name.getText()),
	);

	const changed = nodes
		.map(changedBy)
		.filter((name): name is string => name !== null && !own.has(name));

	return Array.from(new Set(changed));
}

function isDeclared(
	node: ts.Node,
): node is ts.VariableDeclaration | ts.ParameterDeclaration {
	return ts.isVariableDeclaration(node) || ts.isParameter(node);
}

function changedBy(node: ts.Node): string | null {
	if (ts.isBinaryExpression(node)) {
		return isAssignment(node.operatorToken.kind) ? ownerOf(node.left) : null;
	}

	if (ts.isPostfixUnaryExpression(node) || ts.isPrefixUnaryExpression(node)) {
		return STEPPING.has(node.operator) ? ownerOf(node.operand) : null;
	}

	if (!ts.isCallExpression(node)) return null;

	const called = node.expression;

	return ts.isPropertyAccessExpression(called) && CHANGING.has(called.name.text)
		? ownerOf(called.expression)
		: null;
}

function isAssignment(operator: ts.SyntaxKind): boolean {
	return (
		operator >= ts.SyntaxKind.FirstAssignment &&
		operator <= ts.SyntaxKind.LastAssignment
	);
}

/** The value that holds the place written, as `a` does in `a.b[c]`. */
function ownerOf(place: ts.Expression): string | null {
	if (ts.isIdentifier(place)) return place.text;

	if (place.kind === ts.SyntaxKind.ThisKeyword) return "this";

	return ts.isPropertyAccessExpression(place) ||
		ts.isElementAccessExpression(place)
		? ownerOf(place.expression)
		: null;
}
