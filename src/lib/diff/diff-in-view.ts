import type { FileDiff } from "../command-replies.js";
import { buildTree } from "../files/build-tree.js";
import {
	type FileKey,
	fileKey,
	toFileStatusList,
} from "../files/file-status.js";

export type DiffTarget =
	| { readonly kind: "file"; readonly path: FileKey }
	| { readonly kind: "empty" };

/**
 * Decide which file (if any) diff-in-view navigation should land on for a
 * newly-selected commit: the remembered path when the commit still touches
 * it, else the first file in the visible display order.
 */
export function resolveDiffTarget(
	remembered: FileKey | null,
	files: readonly FileDiff[],
	treeViewEnabled: boolean,
): DiffTarget {
	if (files.length === 0) return { kind: "empty" };

	if (
		remembered !== null &&
		files.some((file) => fileKey(file) === remembered)
	) {
		return { kind: "file", path: remembered };
	}

	if (!treeViewEnabled) return { kind: "file", path: fileKey(files[0]) };

	let first = buildTree(toFileStatusList(files))[0];
	while (first.type === "directory") first = first.children[0];

	return { kind: "file", path: first.path };
}
