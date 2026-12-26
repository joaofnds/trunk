import ts from "typescript";

/**
 * Each branch or loop in the body of a test. A branch is a second test, a listed row is a
 * case of `it.each`, and any other is a step for a helper with a name. A counted `for`
 * passes, since it only repeats a step.
 */
export function branchingTests(sources: ReadonlyMap<string, string>): string[] {
	return Array.from(sources).flatMap(([path, source]) => {
		const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest);

		return testBodies(file, file)
			.flatMap(branchesIn)
			.map((branch) => {
				const lines = branch.getText(file).split("\n");

				return `${path}: ${lines[0]}`;
			});
	});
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
