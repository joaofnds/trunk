import ts from "typescript";
import { codeOf } from "./frontend-sources.js";

const EMPTY_LINE_NEXT = /^.*\r?\n[^\S\n]*\r?\n/;

export function crowdedStatements(
	sources: ReadonlyMap<string, string>,
): string[] {
	return Array.from(sources).flatMap(([path, source]) => {
		const file = ts.createSourceFile(
			path,
			codeOf(path, { source }),
			ts.ScriptTarget.Latest,
			true,
		);

		return crowdedIn(file, file).map((statement) => {
			const lines = statement.getText(file).split("\n");

			return `${path}: ${lines[0]}`;
		});
	});
}

function crowdedIn(node: ts.Node, file: ts.SourceFile): ts.Statement[] {
	const aboveResult = statementAboveResult(node);
	const crowded = statementsOf(node)
		.slice(0, -1)
		.filter((statement) => statement === aboveResult || leavesEarly(statement))
		.filter(({ end }) => !EMPTY_LINE_NEXT.test(file.text.slice(end)));

	ts.forEachChild(node, (child) => {
		crowded.push(...crowdedIn(child, file));
	});

	return crowded;
}

function statementsOf(node: ts.Node): readonly ts.Statement[] {
	return ts.isBlock(node) ||
		ts.isSourceFile(node) ||
		ts.isCaseOrDefaultClause(node)
		? node.statements
		: [];
}

function statementAboveResult(node: ts.Node): ts.Statement | undefined {
	if (!ts.isBlock(node) || !ts.isFunctionLike(node.parent)) return undefined;

	const last = node.statements.at(-1);
	const hasResult =
		last !== undefined &&
		ts.isReturnStatement(last) &&
		last.expression !== undefined;

	return hasResult && node.statements.length > 2
		? node.statements.at(-2)
		: undefined;
}

function leavesEarly(statement: ts.Statement): boolean {
	if (!ts.isIfStatement(statement) || statement.elseStatement) return false;

	const then = statement.thenStatement;
	const last = ts.isBlock(then) ? then.statements.at(-1) : then;

	return (
		last !== undefined &&
		(ts.isReturnStatement(last) ||
			ts.isThrowStatement(last) ||
			ts.isBreakOrContinueStatement(last))
	);
}
