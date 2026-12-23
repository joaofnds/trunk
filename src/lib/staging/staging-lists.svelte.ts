import type { FileStatus } from "../command-replies.js";
import { type FileKey, filesUnder } from "../files/file-status.js";
import { FileTreeExpansion } from "../files/file-tree-expansion.svelte.js";
import { createPathFilter, type FilteredFile } from "../files/path-filter.js";
import type { WorkingTree } from "../repo/working-tree.svelte.js";
import type { StagingSection } from "../repo/working-tree-file.js";

interface StagingListView {
	files(): FileStatus[];
	/** The text the lists are filtered by. */
	query(): string;
}

/** One of the panel's lists of changed files. */
export class StagingList {
	/** Whether the list is drawn under its header. */
	open = $state(true);
	readonly files: FileStatus[] = $derived.by(() => this.view.files());
	readonly #filter = $derived.by(() => createPathFilter(this.files));
	/** The files the filter leaves. */
	readonly matches: FilteredFile[] = $derived.by(() =>
		this.#filter(this.view.query()),
	);

	constructor(
		readonly section: StagingSection,
		private readonly view: StagingListView,
	) {}

	/** The files the filter leaves in a folder. */
	under(directory: FileKey): FilteredFile[] {
		return filesUnder(this.matches, directory);
	}
}

/** The three lists the panel sorts changed files into, under one filter. */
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
	 *  be staged or discarded. An empty list under the conflicts is only noise. */
	get showsUnstaged(): boolean {
		if (this.tree.rebasing) return false;
		return this.tree.resolved || this.unstaged.files.length > 0;
	}

	/** How many files changed, whatever the filter leaves. */
	get total(): number {
		return (
			this.conflicted.files.length +
			this.unstaged.files.length +
			this.staged.files.length
		);
	}

	/** Names an action on every file a list shows. Under a filter that is not
	 *  every file, so the name says how many match in place of `unfiltered`. */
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
