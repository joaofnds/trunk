import { dirname, join } from "node:path/posix";
import ts from "typescript";
import { itemAt } from "../src/lib/item-at.js";
import { codeOf, sourcesUnder } from "./frontend-sources.js";

export interface FileImport {
	readonly importer: string;
	readonly imported: string;
}

type FolderImports = ReadonlyMap<
	string,
	ReadonlyMap<string, ReadonlySet<string>>
>;

export function importsUnder(root: string): FileImport[] {
	return Array.from(sourcesUnder(root)).flatMap(([path, source]) =>
		importsIn(path, { source }),
	);
}

export function importsIn(
	path: string,
	{ source }: { readonly source: string },
): FileImport[] {
	return ts
		.preProcessFile(codeOf(path, { source }))
		.importedFiles.filter(({ fileName }) => fileName.startsWith("."))
		.map(({ fileName }) => join(dirname(path), fileName))
		.filter((imported) => !imported.startsWith(".."))
		.map((imported) => ({ importer: path, imported }));
}

export function ringsBetweenFolders(imports: readonly FileImport[]): string[] {
	const folders = importsBetweenFolders(imports);

	return Array.from(folders)
		.flatMap(([from, others]) =>
			Array.from(others).map(([to, files]) => ({
				from,
				to,
				files: Array.from(files),
			})),
		)
		.filter(({ from, to }) => leads(folders, { from: to, to: from }))
		.sort((one, other) => one.files.length - other.files.length)
		.map(({ from, to, files }) => `${from} -> ${to} in ${files.join(", ")}`);
}

function importsBetweenFolders(imports: readonly FileImport[]): FolderImports {
	const folders = new Map<string, Map<string, Set<string>>>();
	for (const { importer, imported } of imports) {
		const from = folderOf(importer);
		const to = folderOf(imported);
		if (from === to) continue;

		const others = folders.get(from) ?? new Map<string, Set<string>>();
		const files = others.get(to) ?? new Set<string>();
		folders.set(from, others.set(to, files.add(importer)));
	}

	return folders;
}

function folderOf(path: string): string {
	return itemAt(path.split("/"), 0).replace(/\.js$/, ".ts");
}

function leads(
	folders: FolderImports,
	{ from, to }: { readonly from: string; readonly to: string },
): boolean {
	const reached = new Set([from]);
	for (const folder of reached) {
		for (const next of folders.get(folder)?.keys() ?? []) reached.add(next);
	}

	return reached.has(to);
}
