import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path/posix";
import ts from "typescript";

/** A file of a source tree and a file it imports, each by its path from the
 *  tree's root. */
interface FileImport {
	readonly importer: string;
	readonly imported: string;
}

/** For each folder, the folders it imports from and its files that do. */
type FolderImports = ReadonlyMap<
	string,
	ReadonlyMap<string, ReadonlySet<string>>
>;

const SVELTE_SCRIPT = /<script\b[^>]*>(.*?)<\/script>/gs;

/** The imports between the files under `root`, tests left out. */
export function importsUnder(root: string): FileImport[] {
	return readdirSync(root, { recursive: true, encoding: "utf8" })
		.filter((path) => /\.(ts|svelte)$/.test(path) && !path.endsWith(".test.ts"))
		.flatMap((path) =>
			importsIn(path, { source: readFileSync(join(root, path), "utf8") }),
		);
}

/** What the file at `path` imports by a relative path, types included. */
export function importsIn(
	path: string,
	{ source }: { readonly source: string },
): FileImport[] {
	const code = path.endsWith(".svelte")
		? Array.from(source.matchAll(SVELTE_SCRIPT))
				.map(([, script]) => script)
				.join("\n")
		: source;

	return ts
		.preProcessFile(code)
		.importedFiles.filter(({ fileName }) => fileName.startsWith("."))
		.map(({ fileName }) => join(dirname(path), fileName))
		.filter((imported) => !imported.startsWith(".."))
		.map((imported) => ({ importer: path, imported }));
}

/** The folders at the root of a tree that a ring of imports joins, as pairs of
 *  the one importing and the one imported, with the files that import. The pair
 *  with the fewest files comes first, since it is the shortest way out of the
 *  ring. A file at the root counts as a folder of its own. */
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
	return path.split("/")[0].replace(/\.js$/, ".ts");
}

/** Whether following imports from `from` arrives at `to`. */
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
