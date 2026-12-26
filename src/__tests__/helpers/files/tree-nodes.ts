import type { TreeNode } from "../../../lib/files/build-tree.js";
import type { FilteredFile } from "../../../lib/files/path-filter.js";
import { makeFile } from "../factories.js";

export function namesOf(nodes: readonly TreeNode[]): string[] {
	return nodes.map((n) => n.name);
}

export function typesOf(nodes: readonly TreeNode[]): string[] {
	return nodes.map((n) => n.type);
}

export function matchedFile(
	path: string,
	positions: readonly number[],
): FilteredFile {
	return { ...makeFile(path), match: { path: positions, oldPath: [] } };
}
