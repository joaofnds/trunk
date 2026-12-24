import type { DirectoryNode, TreeNode } from "./build-tree.js";
import { collectDirPaths } from "./flatten-tree.js";

interface Expansion {
	readonly expanded: boolean;
	readonly exceptions: ReadonlySet<string>;
}

const OPEN: Expansion = { expanded: true, exceptions: new Set() };
const CLOSED: Expansion = { expanded: false, exceptions: new Set() };
const NO_PATHS: ReadonlySet<string> = new Set();

export type DirectoryExpansion = "empty" | "expandable" | "expanded";

export function describeExpansion(
	folders: ReadonlySet<string>,
	{ open }: { readonly open: ReadonlySet<string> },
): DirectoryExpansion {
	if (folders.size === 0) return "empty";
	return open.size === folders.size ? "expanded" : "expandable";
}

/** How the folders of several lists stand together, as one control over all of
 *  them offers to open or close them. */
export function combinedExpansion(
	expansions: readonly DirectoryExpansion[],
): DirectoryExpansion {
	if (expansions.includes("expandable")) return "expandable";
	return expansions.includes("expanded") ? "expanded" : "empty";
}

export class FileTreeExpansion {
	// Mode and query changes reset their expansion. File transfers leave it intact.
	#unfiltered: Expansion = $derived.by(() => {
		this.treeMode();
		return OPEN;
	});
	#filtered: Expansion = $derived.by(() => {
		this.treeMode();
		this.query();
		return OPEN;
	});

	constructor(
		private readonly treeMode: () => boolean,
		private readonly query: () => string,
	) {}

	get #current() {
		return this.query() ? this.#filtered : this.#unfiltered;
	}

	expandedPaths(
		tree: readonly TreeNode[],
		paths: ReadonlySet<string>,
	): ReadonlySet<string> {
		const { expanded, exceptions } = this.#current;
		if (paths.size === 0) return paths;
		if (exceptions.size === 0) return expanded ? paths : NO_PATHS;

		const isOpen = (path: string) => expanded !== exceptions.has(path);
		const openPaths = collectDirPaths(
			tree,
			(node) => isOpen(node.path) && node.compressedParents.every(isOpen),
		);
		if (openPaths.size === paths.size) return paths;

		return openPaths.size === 0 ? NO_PATHS : openPaths;
	}

	setAll(expanded: boolean) {
		this.#replace(expanded ? OPEN : CLOSED);
	}

	setDirectory(node: DirectoryNode, expanded: boolean) {
		const current = this.#current;
		const exceptions = new Set(current.exceptions);
		// Opening a compressed row reveals the chain. Closing it folds its
		// own directory, so siblings below its ancestors stay visible.
		const paths = expanded
			? [...node.compressedParents, node.path]
			: [node.path];
		for (const path of paths) {
			if (expanded === current.expanded) exceptions.delete(path);
			else exceptions.add(path);
		}
		this.#replace({ expanded: current.expanded, exceptions });
	}

	#replace(expansion: Expansion) {
		if (this.query()) this.#filtered = expansion;
		else this.#unfiltered = expansion;
	}
}
