import { basename } from "node:path";
import ts from "typescript";
import type { CodeFile } from "./code-files.js";

/** Vitest takes the thing itself as the title, which a rename then carries
 *  along, and what the group says about it belongs in a group inside. */
export function quotedSubjects(files: readonly CodeFile[]): string[] {
	return files.flatMap(({ path, code, nodes }) => {
		const imported = importedValues(code);
		const tested = new Set([...imported, stemOf(path)]);

		return groupTitles(nodes)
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

function groupTitles(nodes: readonly ts.Node[]): string[] {
	return nodes
		.filter(ts.isCallExpression)
		.filter(({ expression }) => /^describe\b/.test(expression.getText()))
		.flatMap((group) => group.arguments.slice(0, 1))
		.filter(ts.isStringLiteralLike)
		.map(({ text }) => text);
}
