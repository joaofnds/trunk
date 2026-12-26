import {
	buildTree,
	collectFilePaths,
	type DirectoryNode,
	type TreeNode,
} from "./build-tree.js";
import { type FileKey, fileKey } from "./file-status.js";
import {
	type DirectoryExpansion,
	describeExpansion,
	type FileTreeExpansion,
} from "./file-tree-expansion.svelte.js";
import {
	collectDirPaths,
	type FlatFileRow,
	type FlatRow,
	flattenTree,
} from "./flatten-tree.js";
import type { FilteredFile } from "./path-filter.js";

interface FileListRowsView {
	files(): readonly FilteredFile[];
	treeMode(): boolean;
	expansion(): FileTreeExpansion;
	busyFiles(): ReadonlySet<string> | undefined;
}

export class FileListRows {
	readonly #tree = $derived.by(() => buildTree(this.view.files()));
	readonly #directories = $derived.by(() => collectDirPaths(this.#tree));
	readonly #open = $derived.by(() =>
		this.view.expansion().expandedPaths(this.#tree, this.#directories),
	);

	readonly all: readonly FlatRow[] = $derived.by(() =>
		this.view.treeMode()
			? flattenTree(this.#tree, this.#open)
			: this.view.files().map(fileRow),
	);

	readonly expansion: DirectoryExpansion = $derived.by(() =>
		this.view.treeMode()
			? describeExpansion(this.#directories, { open: this.#open })
			: "empty",
	);

	readonly #busyDirectories = $derived.by(() => {
		const holding = new Set<string>();
		const busy = this.view.busyFiles();
		if (busy?.size) collectHolding(this.#tree, busy, holding);
		return holding;
	});

	constructor(private readonly view: FileListRowsView) {}

	changesWith(expanded: boolean): boolean {
		if (this.expansion === "empty") return false;

		return expanded ? this.expansion !== "expanded" : this.#open.size > 0;
	}

	/** Where the list shows a file: its own row, or the folded directory that
	 *  hides it. -1 when the list does not hold it. */
	indexShowing(file: FileKey | null): number {
		if (file === null) return -1;

		return this.all.findIndex((row) => {
			if (row.type === "file") return row.node.path === file;

			return !row.expanded && collectFilePaths([row.node]).includes(file);
		});
	}

	toggle(directory: DirectoryNode): void {
		const expanded = this.#open.has(directory.path);
		this.view.expansion().setDirectory(directory, !expanded);
	}

	holdsBusyFile(directory: DirectoryNode): boolean {
		return this.#busyDirectories.has(directory.path);
	}
}

function fileRow(file: FilteredFile): FlatFileRow {
	return {
		type: "file",
		depth: 0,
		node: { type: "file", name: file.path, path: fileKey(file), file },
		parentPath: null,
	};
}

function collectHolding(
	nodes: readonly TreeNode[],
	files: ReadonlySet<string>,
	holding: Set<string>,
): boolean {
	let found = false;
	for (const node of nodes) {
		if (node.type === "file") {
			found ||= files.has(node.path);
		} else if (collectHolding(node.children, files, holding)) {
			holding.add(node.path);
			found = true;
		}
	}
	return found;
}
