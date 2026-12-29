import ts from "typescript";
import type { CodeFile } from "./code-files.js";

/** A branch is a second test, a listed row is a case of `it.each`, and any
 *  other is a step for a helper with a name. A counted `for` passes, since it
 *  only repeats a step. */
export function branchingTests(files: readonly CodeFile[]): string[] {
	return files.flatMap(({ path, code }) =>
		testBodies(code, code)
			.flatMap(branchesIn)
			.map((branch) => {
				const lines = branch.getText(code).split("\n");

				return `${path}: ${lines[0]}`;
			}),
	);
}

function testBodies(node: ts.Node, file: ts.SourceFile): ts.Node[] {
	if (
		ts.isCallExpression(node) &&
		/^(it|test)\b/.test(node.expression.getText(file))
	) {
		return node.arguments.filter(ts.isFunctionLike);
	}

	return childrenOf(node).flatMap((child) => testBodies(child, file));
}

function branchesIn(node: ts.Node): ts.Node[] {
	const inside = childrenOf(node).flatMap(branchesIn);

	return branches(node) ? [node, ...inside] : inside;
}

function branches(node: ts.Node): boolean {
	return (
		ts.isIfStatement(node) ||
		ts.isConditionalExpression(node) ||
		ts.isSwitchStatement(node) ||
		ts.isTryStatement(node) ||
		ts.isForOfStatement(node) ||
		ts.isForInStatement(node) ||
		ts.isWhileStatement(node) ||
		ts.isDoStatement(node)
	);
}

function childrenOf(node: ts.Node): ts.Node[] {
	const children: ts.Node[] = [];
	ts.forEachChild(node, (child) => {
		children.push(child);
	});

	return children;
}
