import type { FileStatus } from "../command-replies.js";
import { type FileKey, filesUnder } from "../files/file-status.js";
import { FileTreeExpansion } from "../files/file-tree-expansion.svelte.js";
import { createPathFilter, type FilteredFile } from "../files/path-filter.js";
import type { WorkingTree } from "./working-tree.svelte.js";
import type { StagingSection } from "./working-tree-file.js";

interface StagingListView {
	files(): readonly FileStatus[];
	query(): string;
}

export class StagingList {
	open = $state(true);
	readonly files: readonly FileStatus[] = $derived.by(() => this.view.files());
	readonly #filter = $derived.by(() => createPathFilter(this.files));
	readonly matches: readonly FilteredFile[] = $derived.by(() =>
		this.#filter(this.view.query()),
	);

	constructor(
		readonly section: StagingSection,
		private readonly view: StagingListView,
	) {}

	under(directory: FileKey): readonly FilteredFile[] {
		return filesUnder(this.matches, directory);
	}
}

export class StagingLists {
	query = $state("");
	readonly conflicted = this.#list("conflicted");
	readonly unstaged = this.#list("unstaged");
	readonly staged = this.#list("staged");
	readonly expansion: FileTreeExpansion;

	constructor(
		private readonly tree: WorkingTree,
		treeMode: () => boolean,
	) {
		this.expansion = new FileTreeExpansion(treeMode, () => this.query);
	}

	get showsConflicted(): boolean {
		return this.tree.rebasing || !this.tree.resolved;
	}

	/** The user's own edits stay listed beside a merge's conflicts so they can
	 *  be staged or discarded. */
	get showsUnstaged(): boolean {
		if (this.tree.rebasing) return false;
		return this.tree.resolved || this.unstaged.files.length > 0;
	}

	get total(): number {
		return (
			this.conflicted.files.length +
			this.unstaged.files.length +
			this.staged.files.length
		);
	}

	bulkLabel(verb: string, count: number, unfiltered: string): string {
		if (!this.query) return unfiltered;
		return `${verb} ${count} ${count === 1 ? "match" : "matches"}`;
	}

	#list(section: StagingSection): StagingList {
		return new StagingList(section, {
			files: () => this.tree.files(section),
			query: () => this.query,
		});
	}
}
