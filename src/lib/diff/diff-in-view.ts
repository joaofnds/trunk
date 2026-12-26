import type { FileStatus } from "../command-replies.js";
import {
	buildTree,
	type FileNode,
	type TreeNode,
} from "../files/build-tree.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import { itemAt } from "../item-at.js";

export type DiffTarget =
	| { readonly kind: "file"; readonly path: FileKey }
	| { readonly kind: "empty" };

export function resolveDiffTarget(
	remembered: FileKey | null,
	files: readonly FileStatus[],
	treeViewEnabled: boolean,
): DiffTarget {
	const first = files[0];
	if (first === undefined) return { kind: "empty" };

	if (
		remembered !== null &&
		files.some((file) => fileKey(file) === remembered)
	) {
		return { kind: "file", path: remembered };
	}

	if (!treeViewEnabled) return { kind: "file", path: fileKey(first) };

	return { kind: "file", path: firstFileIn(buildTree(files)).path };
}

/** The file the tree draws highest, for a tree that holds one. */
function firstFileIn(tree: readonly TreeNode[]): FileNode {
	const first = itemAt(tree, 0);
	return first.type === "file" ? first : firstFileIn(first.children);
}
