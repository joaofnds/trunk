import { basename } from "node:path";
import ts from "typescript";

/**
 * Each test group whose title spells the function, class or component it tests. Vitest
 * takes the thing itself as the title, which a rename then carries along, and what the
 * group says about it belongs in a group inside.
 */
export function quotedSubjects(sources: ReadonlyMap<string, string>): string[] {
	return Array.from(sources).flatMap(([path, source]) => {
		const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest);
		const imported = importedValues(file);
		const tested = new Set([...imported, stemOf(path)]);

		return groupTitles(file, file)
			.filter((title) => imported.has(title) || opensOn(title, tested))
			.map((title) => `${path}: ${title}`);
	});
}

function stemOf(path: string): string {
	return basename(path).replace(/\..*$/, "");
}

/** A name with no capital in it may be the plain word a sentence starts with. */
function opensOn(title: string, names: ReadonlySet<string>): boolean {
	const word = title.split(" ").at(0) ?? "";

	return /[A-Z]/.test(word) && names.has(word);
}

function importedValues(file: ts.SourceFile): Set<string> {
	return new Set(
		file.statements
			.filter(ts.isImportDeclaration)
			.flatMap(({ importClause }) =>
				importClause && !importClause.isTypeOnly ? valuesOf(importClause) : [],
			),
	);
}

function valuesOf({ name, namedBindings }: ts.ImportClause): string[] {
	const named =
		namedBindings && ts.isNamedImports(namedBindings)
			? namedBindings.elements.filter((element) => !element.isTypeOnly)
			: [];

	return [...(name ? [name] : []), ...named.map((element) => element.name)].map(
		({ text }) => text,
	);
}

function groupTitles(node: ts.Node, file: ts.SourceFile): string[] {
	const titles: string[] = [];

	if (ts.isCallExpression(node)) {
		const title = node.arguments[0];

		if (
			title &&
			ts.isStringLiteralLike(title) &&
			/^describe\b/.test(node.expression.getText(file))
		) {
			titles.push(title.text);
		}
	}

	ts.forEachChild(node, (child) => {
		titles.push(...groupTitles(child, file));
	});

	return titles;
}
