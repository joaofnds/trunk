import ts from "typescript";
import { codeOf } from "./frontend-sources.js";

const EMPTY_LINE_NEXT = /^.*\r?\n[^\S\n]*\r?\n/;

/** Each early return whose next statement has no empty line before it. */
export function crowdedEarlyReturns(
	sources: ReadonlyMap<string, string>,
): string[] {
	return Array.from(sources).flatMap(([path, source]) => {
		const file = ts.createSourceFile(
			path,
			codeOf(path, { source }),
			ts.ScriptTarget.Latest,
		);

		return crowdedIn(file, file).map((statement) => {
			const lines = statement.getText(file).split("\n");

			return `${path}: ${lines[0]}`;
		});
	});
}

function crowdedIn(node: ts.Node, file: ts.SourceFile): ts.Statement[] {
	const crowded = statementsOf(node)
		.slice(0, -1)
		.filter(leavesEarly)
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
