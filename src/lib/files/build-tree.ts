import { itemAt, lastItem } from "../item-at.js";
import { decodeGitName, filePathText, splitFilePath } from "./file-path.js";
import { type FileKey, fileKey, pathKey } from "./file-status.js";
import type { FilteredFile } from "./path-filter.js";

const SLASH = 47;

export interface DirectoryNode {
	readonly type: "directory";
	readonly name: string;
	readonly path: FileKey;
	readonly children: readonly TreeNode[];
	readonly compressedParents: readonly FileKey[];
	readonly positions: readonly number[];
}

export interface FileNode {
	readonly type: "file";
	readonly name: string;
	readonly path: FileKey;
	readonly file: FilteredFile;
}

export type TreeNode = DirectoryNode | FileNode;

type GrowingNode = GrowingDirectory | FileNode;

class GrowingDirectory {
	readonly type = "directory";
	readonly children: GrowingNode[] = [];
	readonly hits = new Set<number>();

	constructor(
		readonly name: string,
		readonly path: FileKey,
	) {}

	get onlyDirectory(): GrowingDirectory | undefined {
		const [child, other] = this.children;

		return other === undefined && child?.type === "directory"
			? child
			: undefined;
	}
}

function matchedPositionsIn(file: FilteredFile, directory: string) {
	const match = file.match;
	if (
		!match?.oldPath.length ||
		!file.old_path ||
		splitFilePath(filePathText(file.old_path, file.old_path_bytes))
			.directory !== directory
	) {
		return match?.path;
	}

	return [...match.path, ...match.oldPath].sort((a, b) => a - b);
}

/** Files go in as given so each directory inherits the rank of its first
 *  matching descendant. */
export function buildTree(files: readonly FilteredFile[]): readonly TreeNode[] {
	const directories = new Directories();
	for (const file of files) directories.insert(file);

	const arranged = files[0]?.match === undefined ? byName : asRanked;

	return finished(directories.roots, arranged);
}

class Directories {
	readonly roots: GrowingNode[] = [];
	readonly #byPath = new Map<FileKey, GrowingDirectory>();
	readonly #above = new Map<string, readonly GrowingDirectory[]>();

	insert(file: FilteredFile): void {
		const { directory, name } = splitFilePath(
			filePathText(file.path, file.path_bytes),
		);
		const above = this.#directoriesAbove(file, directory);
		const positions = matchedPositionsIn(file, directory);
		if (positions) this.#match(above, positions);

		const siblings = above.at(-1)?.children ?? this.roots;
		siblings.push({ type: "file", name, path: fileKey(file), file });
	}

	#directoriesAbove(
		file: FilteredFile,
		directory: string,
	): readonly GrowingDirectory[] {
		const labels = directory ? directory.split("/") : [];
		if (file.path_bytes) {
			return this.#chain(
				labels,
				rawDirectoryPaths(file.path, file.path_bytes, labels.length),
			);
		}

		const known = this.#above.get(directory);
		if (known) return known;

		const above = this.#chain(labels, directoryPaths(labels));
		this.#above.set(directory, above);

		return above;
	}

	#chain(
		labels: readonly string[],
		paths: readonly FileKey[],
	): GrowingDirectory[] {
		const chain: GrowingDirectory[] = [];
		let siblings = this.roots;
		for (const [index, label] of labels.entries()) {
			const node = this.#directory(itemAt(paths, index), label, siblings);
			chain.push(node);
			siblings = node.children;
		}

		return chain;
	}

	#directory(
		path: FileKey,
		name: string,
		siblings: GrowingNode[],
	): GrowingDirectory {
		const known = this.#byPath.get(path);
		if (known) return known;

		const node = new GrowingDirectory(name, path);
		this.#byPath.set(path, node);
		siblings.push(node);

		return node;
	}

	#match(
		above: readonly GrowingDirectory[],
		positions: readonly number[],
	): void {
		let start = 0;
		for (const node of above) {
			const end = start + node.name.length;
			for (const position of positions) {
				if (position >= start && position <= end) {
					node.hits.add(position - start);
				}
			}
			start = end + 1;
		}
	}
}

function directoryPaths(labels: readonly string[]): FileKey[] {
	return labels.map((_, index) =>
		pathKey(labels.slice(0, index + 1).join("/")),
	);
}

/** Two directories whose paths are not UTF-8 can read alike, and only their
 *  bytes tell them apart. */
function rawDirectoryPaths(
	path: string,
	bytes: readonly number[],
	count: number,
): FileKey[] {
	const segments = path.split("/");
	const paths: FileKey[] = [];
	let byteEnd = -1;
	while (paths.length < count) {
		byteEnd = bytes.indexOf(SLASH, byteEnd + 1);
		const raw = bytes.slice(0, byteEnd);
		const text = decodeGitName(raw);
		const escaped = segments.slice(0, paths.length + 1).join("/");
		paths.push(text === undefined ? pathKey(escaped, raw) : pathKey(text));
	}

	return paths;
}

type Arrangement = (nodes: readonly TreeNode[]) => readonly TreeNode[];

function asRanked(nodes: readonly TreeNode[]): readonly TreeNode[] {
	return nodes;
}

function byName(nodes: readonly TreeNode[]): readonly TreeNode[] {
	return Array.from(nodes).sort(directoriesFirstByName);
}

function finished(
	nodes: readonly GrowingNode[],
	arranged: Arrangement,
): readonly TreeNode[] {
	return arranged(
		nodes.map((node) => (node.type === "file" ? node : joined(node, arranged))),
	);
}

function joined(
	directory: GrowingDirectory,
	arranged: Arrangement,
): DirectoryNode {
	const chain = chainFrom(directory);
	const last = lastItem(chain);
	const name = chain.map((link) => link.name).join("/");
	const positions = hitsAlong(chain);

	return {
		type: "directory",
		name: positions.includes(name.length) ? `${name}/` : name,
		path: last.path,
		children: finished(last.children, arranged),
		compressedParents: chain.slice(0, -1).map(({ path }) => path),
		positions,
	};
}

function chainFrom(directory: GrowingDirectory): GrowingDirectory[] {
	const chain: GrowingDirectory[] = [];
	for (
		let next: GrowingDirectory | undefined = directory;
		next;
		next = next.onlyDirectory
	) {
		chain.push(next);
	}

	return chain;
}

function hitsAlong(chain: readonly GrowingDirectory[]): number[] {
	const positions: number[] = [];
	let start = 0;
	for (const link of chain) {
		for (const hit of link.hits) positions.push(start + hit);
		start += link.name.length + 1;
	}

	return positions.sort((a, b) => a - b);
}

const fileNameOrder = new Intl.Collator(undefined, { sensitivity: "base" });

function directoriesFirstByName(one: TreeNode, other: TreeNode): number {
	if (one.type !== other.type) return one.type === "directory" ? -1 : 1;

	return fileNameOrder.compare(one.name, other.name);
}

export function filesIn(nodes: readonly TreeNode[]): FilteredFile[] {
	return nodes.flatMap((node) =>
		node.type === "file" ? [node.file] : filesIn(node.children),
	);
}

export function collectFilePaths(nodes: readonly TreeNode[]): FileKey[] {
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
