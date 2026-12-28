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

class StagingList {
	open = $state(true);
	readonly files: readonly FileStatus[] = $derived.by(() => this.view.files());
	readonly #filter = $derived.by(() => createPathFilter(this.files));
	readonly matches: readonly FilteredFile[] = $derived.by(() =>
		this.#filter(this.view.query()),
	);

	constructor(private readonly view: StagingListView) {}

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

	get showsUnstaged(): boolean {
		return !this.showsConflicted || this.unstaged.files.length > 0;
	}

	/** The sections whose files show, from the top. */
	get open(): readonly StagingSection[] {
		return this.#shown.filter((section) => this[section].open);
	}

	followsFiles(section: StagingSection): boolean {
		const above = this.#shown[this.#shown.indexOf(section) - 1];

		return above !== undefined && this[above].open;
	}

	/** A file staged in part is in two lists. */
	get total(): number {
		const listed = [this.conflicted, this.unstaged, this.staged].flatMap(
			({ files }) => files.map(({ path }) => path),
		);

		return new Set(listed).size;
	}

	bulkLabel(verb: string, count: number, unfiltered: string): string {
		if (!this.query) return unfiltered;

		return `${verb} ${count} ${count === 1 ? "Match" : "Matches"}`;
	}

	get #shown(): readonly StagingSection[] {
		const shown: StagingSection[] = [];
		if (this.showsConflicted) shown.push("conflicted");
		if (this.showsUnstaged) shown.push("unstaged");
		shown.push("staged");

		return shown;
	}

	#list(section: StagingSection): StagingList {
		return new StagingList({
			files: () => this.tree.files(section),
			query: () => this.query,
		});
	}
}
