import ts from "typescript";
import { type CodeFile, placeOf } from "./code-files.js";

const LONGEST_PARAGRAPH = 4;
const EMPTY_LINE = /\n[^\S\n]*\r?\n/;
const EMPTY_LINE_NEXT = /^.*\r?\n[^\S\n]*\r?\n/;

export function crowdedStatements(files: readonly CodeFile[]): string[] {
	return files.flatMap(({ code, nodes }) =>
		nodes
			.flatMap((node) => crowdedIn(node, code))
			.map((statement) => {
				const lines = statement.getText(code).split("\n");

				return `${placeOf(statement, code)}: ${lines[0]}`;
			}),
	);
}

/** Where each long body starts that names a value and acts on one with no
 *  empty line anywhere in it. */
export function unbrokenBodies(files: readonly CodeFile[]): string[] {
	return files.flatMap(({ code, nodes }) =>
		nodes
			.filter(ts.isBlock)
			.filter((body) => ts.isFunctionLike(body.parent))
			.filter((body) => isUnbroken(body.statements, code))
			.map((body) => placeOf(body, code)),
	);
}

function isUnbroken(
	statements: readonly ts.Statement[],
	file: ts.SourceFile,
): boolean {
	const first = statements[0];
	const last = statements.at(-1);
	if (!first || !last || statements.length <= LONGEST_PARAGRAPH) return false;

	const names = statements.filter(ts.isVariableStatement).length;
	const text = file.text.slice(first.getStart(file), last.getStart(file));

	return names > 0 && names < statements.length && !EMPTY_LINE.test(text);
}

function crowdedIn(node: ts.Node, file: ts.SourceFile): ts.Statement[] {
	const aboveResult = statementAboveResult(node);

	return statementsOf(node)
		.slice(0, -1)
		.filter((statement) => statement === aboveResult || leavesEarly(statement))
		.filter(({ end }) => !EMPTY_LINE_NEXT.test(file.text.slice(end)));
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
	if (ts.isIfStatement(statement)) {
		return !statement.elseStatement && endsByLeaving(statement.thenStatement);
	}

	if (ts.isTryStatement(statement)) {
		return (
			statement.catchClause !== undefined &&
			endsByLeaving(statement.catchClause.block)
		);
	}

	return (
		ts.isSwitchStatement(statement) &&
		statement.caseBlock.clauses.some(({ statements }) => {
			const last = statements.at(-1);

			return last !== undefined && leavesTheFunction(last);
		})
	);
}

function endsByLeaving(body: ts.Statement): boolean {
	const last = ts.isBlock(body) ? body.statements.at(-1) : body;

	return (
		last !== undefined &&
		(leavesTheFunction(last) || ts.isBreakOrContinueStatement(last))
	);
}

function leavesTheFunction(statement: ts.Statement): boolean {
	return ts.isReturnStatement(statement) || ts.isThrowStatement(statement);
}
