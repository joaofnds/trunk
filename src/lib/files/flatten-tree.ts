import type { DirectoryNode, FileNode, TreeNode } from "./build-tree.js";

export interface FlatFileRow {
	type: "file";
	depth: number;
	node: FileNode;
	parentPath: string | null;
}

export interface FlatDirRow {
	type: "directory";
	depth: number;
	node: DirectoryNode;
	expanded: boolean;
	parentPath: string | null;
}

export type FlatRow = FlatFileRow | FlatDirRow;

/**
 * Flatten a nested TreeNode[] into a flat array of rows, honoring the expanded set.
 *
 * - Collapsed directories appear as a single row with expanded: false
 * - Expanded directories show their children at depth + 1
 * - Order is preserved from the input (directories before files per buildTree)
 */
export function flattenTree(
	nodes: TreeNode[],
	expanded: ReadonlySet<string>,
): FlatRow[] {
	const rows: FlatRow[] = [];

	function append(
		children: TreeNode[],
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

/**
 * Collect directory paths, visiting descendants even if a parent is excluded.
 */
export function collectDirPaths(
	nodes: TreeNode[],
	include?: (node: DirectoryNode) => boolean,
): Set<string> {
	const paths = new Set<string>();
	function collect(children: TreeNode[]) {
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
