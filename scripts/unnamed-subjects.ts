import { basename, dirname, join } from "node:path";
import ts from "typescript";

/**
 * Each outermost statement of a test file that leaves out what it tests: a test in no
 * group, and in a file named after the component beside it, a group that does not take
 * the component itself. Vitest takes the component as the title, so a rename carries it
 * along and the report opens on what broke.
 */
export function unnamedSubjects(
	sources: ReadonlyMap<string, string>,
	components: ReadonlySet<string>,
): string[] {
	return Array.from(sources).flatMap(([path, source]) => {
		const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest);
		const component = componentBeside(path, components);

		return outermostCalls(file)
			.filter((call) => leavesOutSubject(call, component, file))
			.map((call) => `${path}: ${call.getText(file).split("\n").at(0)}`);
	});
}

function componentBeside(
	path: string,
	components: ReadonlySet<string>,
): string | undefined {
	const name = basename(path).replace(/\..*$/, "");

	return components.has(join(dirname(path), `${name}.svelte`))
		? name
		: undefined;
}

function outermostCalls(file: ts.SourceFile): ts.CallExpression[] {
	return file.statements
		.filter(ts.isExpressionStatement)
		.map((statement) => statement.expression)
		.filter(ts.isCallExpression);
}

function leavesOutSubject(
	call: ts.CallExpression,
	component: string | undefined,
	file: ts.SourceFile,
): boolean {
	const called = call.expression.getText(file);

	if (/^(it|test)\b/.test(called)) {
		return true;
	}

	return (
		component !== undefined &&
		/^describe\b/.test(called) &&
		call.arguments.at(0)?.getText(file) !== component
	);
}
