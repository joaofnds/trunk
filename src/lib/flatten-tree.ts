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
	depth: number = 0,
	parentPath: string | null = null,
): FlatRow[] {
	const result: FlatRow[] = [];
	appendRows(nodes, expanded, depth, parentPath, result);
	return result;
}

function appendRows(
	nodes: TreeNode[],
	expanded: ReadonlySet<string>,
	depth: number,
	parentPath: string | null,
	result: FlatRow[],
): void {
	for (const node of nodes) {
		if (node.type === "directory") {
			const isExpanded = expanded.has(node.path);
			result.push({
				type: "directory",
				depth,
				node,
				expanded: isExpanded,
				parentPath,
			});
			if (isExpanded) {
				appendRows(node.children, expanded, depth + 1, node.path, result);
			}
		} else {
			result.push({ type: "file", depth, node, parentPath });
		}
	}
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

/**
 * Find the index of a row matching a given path, or 0 if not found.
 */
export function findFocusIndex(rows: FlatRow[], path: string): number {
	if (rows.length === 0) return 0;
	const idx = rows.findIndex((r) => r.node.path === path);
	return Math.max(idx, 0);
}
