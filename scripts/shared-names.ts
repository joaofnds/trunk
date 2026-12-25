import { dirname, join } from "node:path/posix";
import ts from "typescript";
import { codeOf } from "./frontend-sources.js";

/** A name one file uses, and the file that declares what it stands for. */
interface KnownName {
	readonly name: string;
	readonly declaredIn: string;
	/** Whether any file but the one declaring it can use it. */
	readonly shared: boolean;
}

/** The names that stand for two things in one feature, where files share one of
 *  the two. A feature is a folder of `lib` and the folder of `components`
 *  named after it. */
export function sharedNames(sources: ReadonlyMap<string, string>): string[] {
	const features = Map.groupBy(sources, ([path]) => featureOf(path));
	features.delete(NO_FEATURE);

	return Array.from(features).flatMap(([feature, inIt]) => {
		const names = inIt.flatMap(([path, source]) =>
			namesIn(path, { code: codeOf(path, { source }) }),
		);

		return Array.from(Map.groupBy(names, ({ name }) => name))
			.filter(([, uses]) => uses.some(({ shared }) => shared))
			.map(([name, uses]) => ({ name, places: placesOf(uses) }))
			.filter(({ places }) => places.length > 1)
			.map(
				({ name, places }) =>
					`${feature} calls both ${places.join(" and ")} ${name}`,
			);
	});
}

function placesOf(uses: readonly KnownName[]): string[] {
	return Array.from(new Set(uses.map(({ declaredIn }) => declaredIn))).sort();
}

/** Where the files that belong to no one feature stand. */
const NO_FEATURE = "";

function featureOf(path: string): string {
	return dirname(path).split("/").slice(1).join("/");
}

function namesIn(path: string, { code }: { readonly code: string }) {
	const file = ts.createSourceFile(path, code, ts.ScriptTarget.Latest);

	return file.statements.flatMap((statement) =>
		ts.isImportDeclaration(statement)
			? importedBy(path, statement)
			: declaredBy(path, statement),
	);
}

/** What another file can use, and every type, since a type kept to its own file
 *  still reads as the one beside it. A component's exports are the methods it
 *  offers, and views that answer the same calls share their names on purpose. */
function declaredBy(path: string, statement: ts.Statement): KnownName[] {
	const shared = path.endsWith(".ts") && isExported(statement);
	const names = shared || declaresType(statement) ? namesOf(statement) : [];

	return names.map((name) => ({
		name,
		declaredIn: withoutExtension(path),
		shared,
	}));
}

function isExported(statement: ts.Statement): boolean {
	const modifiers = ts.canHaveModifiers(statement)
		? ts.getModifiers(statement)
		: undefined;

	return (
		modifiers?.some(({ kind }) => kind === ts.SyntaxKind.ExportKeyword) ?? false
	);
}

type TypeDeclaration =
	| ts.InterfaceDeclaration
	| ts.TypeAliasDeclaration
	| ts.ClassDeclaration
	| ts.EnumDeclaration;

function declaresType(statement: ts.Statement): statement is TypeDeclaration {
	return (
		ts.isInterfaceDeclaration(statement) ||
		ts.isTypeAliasDeclaration(statement) ||
		ts.isClassDeclaration(statement) ||
		ts.isEnumDeclaration(statement)
	);
}

function namesOf(statement: ts.Statement): string[] {
	if (ts.isVariableStatement(statement)) {
		return statement.declarationList.declarations.flatMap(({ name }) =>
			ts.isIdentifier(name) ? [name.text] : [],
		);
	}

	const named = declaresType(statement) || ts.isFunctionDeclaration(statement);
	return named && statement.name ? [statement.name.text] : [];
}

function importedBy(
	path: string,
	statement: ts.ImportDeclaration,
): KnownName[] {
	const names = statement.importClause?.namedBindings;
	const from = statement.moduleSpecifier;
	if (!names || !ts.isNamedImports(names) || !ts.isStringLiteral(from)) {
		return [];
	}

	const declaredIn = from.text.startsWith(".")
		? withoutExtension(join(dirname(path), from.text))
		: from.text;

	return names.elements.map(({ name }) => ({
		name: name.text,
		declaredIn,
		shared: true,
	}));
}

/** A module's file ends in `.ts`, and an import of it in `.js`. */
function withoutExtension(path: string): string {
	return path.replace(/\.[jt]s$/, "");
}
