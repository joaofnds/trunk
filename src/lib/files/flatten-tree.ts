import type { DirectoryNode, FileNode, TreeNode } from "./build-tree.js";

export interface FlatFileRow {
	readonly type: "file";
	readonly depth: number;
	readonly node: FileNode;
	readonly parentPath: string | null;
}

export interface FlatDirRow {
	readonly type: "directory";
	readonly depth: number;
	readonly node: DirectoryNode;
	readonly expanded: boolean;
	readonly parentPath: string | null;
}

export type FlatRow = FlatFileRow | FlatDirRow;

export function flattenTree(
	nodes: readonly TreeNode[],
	expanded: ReadonlySet<string>,
): FlatRow[] {
	const rows: FlatRow[] = [];

	function append(
		children: readonly TreeNode[],
		depth: number,
		parentPath: string | null,
	): void {
		for (const node of children) {
			if (node.type === "file") {
				rows.push({ type: "file", depth, node, parentPath });
				continue;
			}

			const isExpanded = expanded.has(node.path);
			rows.push({
				type: "directory",
				depth,
				node,
				expanded: isExpanded,
				parentPath,
			});
			if (isExpanded) append(node.children, depth + 1, node.path);
		}
	}

	append(nodes, 0, null);

	return rows;
}

export function collectDirPaths(
	nodes: readonly TreeNode[],
	include?: (node: DirectoryNode) => boolean,
): Set<string> {
	const paths = new Set<string>();
	function collect(children: readonly TreeNode[]) {
		for (const node of children) {
			if (node.type === "directory") {
				if (!include || include(node)) paths.add(node.path);
				collect(node.children);
			}
		}
	}
	collect(nodes);

	return paths;
}
