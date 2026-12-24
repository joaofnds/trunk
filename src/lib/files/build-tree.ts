import { decodeGitName, filePathText, splitFilePath } from "./file-path.js";
import { type FileKey, fileKey, pathKey } from "./file-status.js";
import type { FilteredFile } from "./path-filter.js";

const SLASH = 47;

/** A directory, joined with each one below it that is all it holds, so that
 *  `src/lib` takes one row rather than two. */
export interface DirectoryNode {
	readonly type: "directory";
	readonly name: string;
	readonly path: FileKey;
	readonly children: readonly TreeNode[];
	readonly compressedParents: readonly FileKey[];
	/** The characters of `name` a filter matched. */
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

function directoryMatches(file: FilteredFile, directory: string) {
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
export function buildTree(files: readonly FilteredFile[]): TreeNode[] {
	const directories = new Directories();
	for (const file of files) directories.insert(file);

	return finished(directories.roots, files[0]?.match !== undefined);
}

class Directories {
	readonly roots: GrowingNode[] = [];
	readonly #byPath = new Map<string, GrowingDirectory>();
	readonly #above = new Map<string, readonly GrowingDirectory[]>();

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
		let siblings = this.roots;
		return labels.map((label, index) => {
			const node = this.#directory(paths[index], label, siblings);
			siblings = node.children;
			return node;
		});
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
	let path = "";
	return labels.map((label) => {
		path = path ? `${path}/${label}` : label;
		return pathKey(path);
	});
}

/** Two directories whose paths are not UTF-8 can read alike, and only their
 *  bytes tell them apart. */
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

function finished(nodes: readonly GrowingNode[], ranked: boolean): TreeNode[] {
	const tree = nodes.map((node) =>
		node.type === "file" ? node : joined(node, ranked),
	);

	return ranked ? tree : tree.sort(directoriesFirstByName);
}

function joined(directory: GrowingDirectory, ranked: boolean): DirectoryNode {
	const chain = chainFrom(directory);
	const last = chain[chain.length - 1];
	const name = chain.map((link) => link.name).join("/");
	const positions = hitsAlong(chain);

	return {
		type: "directory",
		name: positions.includes(name.length) ? `${name}/` : name,
		path: last.path,
		children: finished(last.children, ranked),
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
	let reached = 0;
	const positions = chain.flatMap(({ name, hits }) => {
		const start = reached;
		reached += name.length + 1;
		return Array.from(hits).map((hit) => start + hit);
	});

	return positions.sort((a, b) => a - b);
}

const fileNameOrder = new Intl.Collator(undefined, { sensitivity: "base" });

function directoriesFirstByName(a: TreeNode, b: TreeNode): number {
	if (a.type !== b.type) return a.type === "directory" ? -1 : 1;

	return fileNameOrder.compare(a.name, b.name);
}

export function countFiles(nodes: readonly TreeNode[]): number {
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
