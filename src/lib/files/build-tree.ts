import { decodeGitName, filePathText, splitFilePath } from "./file-path.js";
import { type FileKey, fileKey, pathKey } from "./file-status.js";
import type { FilteredFile } from "./path-filter.js";

const SLASH = 47;

export interface DirectoryNode {
	type: "directory";
	name: string; // Display name, may be compressed ("src/lib")
	path: FileKey; // Full relative path prefix ("src/lib")
	children: TreeNode[];
	compressedParents?: string[];
	positions?: number[];
}

export interface FileNode {
	type: "file";
	name: string; // Filename only ("App.svelte")
	path: FileKey; // Full relative path ("src/App.svelte")
	file: FilteredFile; // Original FileStatus for downstream rendering
}

export type TreeNode = DirectoryNode | FileNode;

function directoryMatches(file: FilteredFile, directory: string) {
	const match = file.match;
	if (
		!match?.oldPath.length ||
		!file.old_path ||
		splitFilePath(filePathText(file.old_path, file.old_path_bytes))
			.directory !== directory
	)
		return match?.path;

	return [...match.path, ...match.oldPath].sort((a, b) => a - b);
}

/** Insert files in input order so each directory inherits the rank of its
 *  first matching descendant. Unfiltered trees use the normal alphabetical
 *  directory-first order. */
export function buildTree(files: FilteredFile[]): TreeNode[] {
	const directories = new Directories();
	for (const file of files) directories.insert(file);

	finishTree(
		directories.roots,
		files[0]?.match !== undefined,
		directories.matched,
	);
	return directories.roots;
}

/** The directories of a tree still being built, each found again by its path. */
class Directories {
	readonly roots: TreeNode[] = [];
	/** Where in its own name, or the slash after it, each directory was
	 *  matched. */
	readonly matched = new Map<DirectoryNode, Set<number>>();
	readonly #byPath = new Map<string, DirectoryNode>();
	/** The directories above every file in a directory, outermost first. */
	readonly #above = new Map<string, DirectoryNode[]>();

	insert(file: FilteredFile): void {
		const { directory, name } = splitFilePath(
			filePathText(file.path, file.path_bytes),
		);
		const above = this.#directoriesAbove(file, directory);
		const positions = directoryMatches(file, directory);
		if (positions) this.#match(above, positions);

		const siblings = above.at(-1)?.children ?? this.roots;
		siblings.push({ type: "file", name, path: fileKey(file), file });
	}

	#directoriesAbove(file: FilteredFile, directory: string): DirectoryNode[] {
		const labels = directory ? directory.split("/") : [];
		if (file.path_bytes)
			return this.#chain(
				labels,
				rawDirectoryPaths(file.path, file.path_bytes, labels.length),
			);

		const known = this.#above.get(directory);
		if (known) return known;

		const above = this.#chain(labels, directoryPaths(labels));
		this.#above.set(directory, above);
		return above;
	}

	#chain(labels: string[], paths: FileKey[]): DirectoryNode[] {
		let siblings = this.roots;
		return labels.map((label, index) => {
			const node = this.#directory(paths[index], label, siblings);
			siblings = node.children;
			return node;
		});
	}

	/** The directory at `path`, added to `siblings` when this is the first file
	 *  under it. */
	#directory(path: FileKey, name: string, siblings: TreeNode[]): DirectoryNode {
		const known = this.#byPath.get(path);
		if (known) return known;

		const node: DirectoryNode = { type: "directory", name, path, children: [] };
		this.#byPath.set(path, node);
		siblings.push(node);
		return node;
	}

	/** Keeps on each directory of `above` the `positions` that fall on its name,
	 *  out of those matched in all their names joined by slashes. */
	#match(above: DirectoryNode[], positions: readonly number[]): void {
		let start = 0;
		for (const node of above) {
			const end = start + node.name.length;
			for (const position of positions) {
				if (position < start || position > end) continue;

				const hits = this.matched.get(node) ?? new Set<number>();
				hits.add(position - start);
				this.matched.set(node, hits);
			}
			start = end + 1;
		}
	}
}

/** The path of each directory `labels` leads through, outermost first. */
function directoryPaths(labels: string[]): FileKey[] {
	let path = "";
	return labels.map((label) => {
		path = path ? `${path}/${label}` : label;
		return pathKey(path);
	});
}

/** The same for a file whose path is not UTF-8, since two directories can read
 *  alike and only their bytes tell them apart. */
function rawDirectoryPaths(
	path: string,
	bytes: readonly number[],
	count: number,
): FileKey[] {
	const segments = path.split("/");
	let byteEnd = -1;
	return Array.from({ length: count }, (_, index) => {
		byteEnd = bytes.indexOf(SLASH, byteEnd + 1);
		const raw = bytes.slice(0, byteEnd);
		const text = decodeGitName(raw);
		return text === undefined
			? pathKey(segments.slice(0, index + 1).join("/"), raw)
			: pathKey(text);
	});
}

function finishTree(
	nodes: TreeNode[],
	ranked: boolean,
	matched: Map<DirectoryNode, Set<number>>,
): void {
	for (const node of nodes) {
		if (node.type === "file") continue;

		const positions = joinOnlyDirectories(node, matched);
		if (positions.length > 0) node.positions = positions.sort((a, b) => a - b);
		finishTree(node.children, ranked, matched);
	}

	if (!ranked) sortNodes(nodes);
}

/** Draws `node` and each directory that is all the one above it holds as one
 *  row, and returns where in their joined name they were matched. */
function joinOnlyDirectories(
	node: DirectoryNode,
	matched: Map<DirectoryNode, Set<number>>,
): number[] {
	const positions = [...(matched.get(node) ?? [])];
	for (let next = onlyDirectoryIn(node); next; next = onlyDirectoryIn(next)) {
		const start = node.name.length + 1;
		for (const position of matched.get(next) ?? [])
			positions.push(start + position);

		node.compressedParents ??= [];
		node.compressedParents.push(node.path);
		node.name += `/${next.name}`;
		node.path = next.path;
		node.children = next.children;
	}

	const slash = node.name.length;
	if (positions.includes(slash)) node.name += "/";
	return positions;
}

function onlyDirectoryIn(node: DirectoryNode): DirectoryNode | undefined {
	const [child, other] = node.children;
	return other === undefined && child?.type === "directory" ? child : undefined;
}

const fileNameOrder = new Intl.Collator(undefined, { sensitivity: "base" });

/**
 * Sort nodes: directories before files,
 * alphabetically case-insensitive within each group.
 */
function sortNodes(nodes: TreeNode[]): void {
	nodes.sort((a, b) => {
		if (a.type !== b.type) return a.type === "directory" ? -1 : 1;
		return fileNameOrder.compare(a.name, b.name);
	});
}

/**
 * Count the total number of files (recursively) within a tree node array.
 * Counts only file nodes, not directory nodes.
 */
export function countFiles(nodes: TreeNode[]): number {
	let count = 0;
	for (const node of nodes) {
		if (node.type === "file") {
			count++;
		} else {
			count += countFiles(node.children);
		}
	}
	return count;
}

/**
 * Collect all file paths recursively from a tree node array.
 */
export function collectFilePaths(nodes: TreeNode[]): FileKey[] {
	const paths: FileKey[] = [];
	for (const node of nodes) {
		if (node.type === "file") {
			paths.push(node.path);
		} else {
			paths.push(...collectFilePaths(node.children));
		}
	}
	return paths;
}
