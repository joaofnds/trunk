import type { CoalescedTask } from "../coalesced-task.js";
import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileStatus } from "../command-replies.js";
import type { DiffWorkingTree } from "../diff/diff-working-tree.js";
import { type FileKey, pathKey } from "../files/file-status.js";
import type { SelectionState } from "../graph/compare-select.js";
import type { GraphPages } from "../graph/graph-pages.svelte.js";
import type { MergePicksStore } from "../merge/merge-picks.js";
import type { ReviewComposerTarget } from "../review/composer-target.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { Scheduler } from "../scheduler.js";
import { StagingSelection } from "../staging/staging-selection.svelte.js";
import type { WorkingTree } from "../staging/working-tree.svelte.js";
import type { StagingSection } from "../staging/working-tree-file.js";
import {
	type CommitGraphView,
	CommitNavigation,
} from "./commit-navigation.svelte.js";
import { CommitSelection } from "./commit-selection.svelte.js";
import { Comparison } from "./comparison.svelte.js";
import { type OpenDiff, OpenDiffs } from "./open-diffs.svelte.js";
import { OpenWorkingFiles } from "./open-working-files.svelte.js";

interface OpenFilesView {
	readonly scheduler: Scheduler;
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly treeView: () => boolean;
	readonly loadDetailPanel: () => Promise<unknown>;
	readonly pages: GraphPages;
	readonly workingTree: WorkingTree;
	readonly mergePicks: MergePicksStore;
	readonly review: RepoReview;
	readonly graph: () => CommitGraphView | null;
	readonly filtered: (section: StagingSection) => readonly FileStatus[] | null;
	readonly showsFiles: () => boolean;
	readonly openDetailPane: () => void;
	readonly onopencurrent: () => void;
	readonly onjump: () => void;
	readonly onlocalwork: () => void;
}

export class OpenFiles {
	readonly commit: CommitSelection;
	readonly comparison: Comparison;
	readonly navigation: CommitNavigation;
	readonly staging: StagingSelection;
	readonly diffs: OpenDiffs;
	readonly workingTree: DiffWorkingTree;
	readonly #working: OpenWorkingFiles;

	constructor(private readonly view: OpenFilesView) {
		this.#working = new OpenWorkingFiles(view);
		this.commit = this.#commitSelection();
		this.comparison = new Comparison(view.repository, view.options);
		this.navigation = this.#commitNavigation();
		this.staging = this.#stagingSelection();
		this.diffs = new OpenDiffs({
			comparison: this.comparison,
			commit: this.commit,
			workingFiles: this.#working,
		});
		this.workingTree = this.#diffWorkingTree();
	}

	readsAfter(paths: readonly string[]): CoalescedTask[] {
		return this.#working.readsAfter(paths);
	}

	readonly current = async (path: FileKey): Promise<void> => {
		this.navigation.cancelPress();
		this.view.onopencurrent();
		const read = this.#working.current.open({ path });
		this.#closeDiffsOverCurrent();
		this.view.review.session.showDiff();

		await read;
	};

	async again(diff: OpenDiff | null, selection: SelectionState): Promise<void> {
		if (diff === null) {
			await this.#showAlone(selection);
			return;
		}

		switch (diff.kind) {
			case "comparison":
				await this.navigation.showComparedFile(selection, diff.path);
				return;
			case "commit":
				await this.#ofCommit(diff.commit, diff.path);
				return;
			case "working tree":
				if (await this.#showAlone(selection)) {
					await this.staging.open(diff.path, diff.side);
				}
				return;
			case "conflict":
				if (await this.#showAlone(selection)) {
					await this.staging.open(diff.path, "conflicted");
				}
				return;
			case "current file":
				if (await this.#showAlone(selection)) await this.current(diff.path);
		}
	}

	readonly commented = async (target: ReviewComposerTarget): Promise<void> => {
		const { context, kind, commitOid, filePath } = target;
		if (context !== "normal" || !filePath) {
			throw new Error("Could not restore the saved comment view.");
		}

		const path = pathKey(filePath);
		if (kind === "commit") {
			await this.#ofCommit(commitOid, path);
		} else if (kind === "staged" || kind === "unstaged") {
			await this.staging.open(path, kind);
		} else {
			await this.current(path);
		}
	};

	close(): void {
		this.navigation.cancelPress();
		this.diffs.close();
	}

	clear(): void {
		if (this.comparison.requested !== null) this.comparison.close();
		this.navigation.clear();
	}

	closeAll(): void {
		this.#closeDiffsOverCurrent();
		this.#leaveCurrent();
	}

	/** A rewrite replaces the commits and the index the open files were read
	 *  from. */
	closeRewritten(): void {
		this.#working.staging.close();
		this.navigation.clear();
	}

	dispose(): void {
		this.#working.dispose();
	}

	#ofCommit(oid: string, path: FileKey): Promise<void> {
		return this.navigation.select(oid, {
			open: () => this.navigation.openFileAt(path),
		});
	}

	async #showAlone(selection: SelectionState): Promise<boolean> {
		this.closeAll();
		const shown = this.navigation.show(selection);
		const isCurrent = this.navigation.intent();
		await shown;

		return isCurrent();
	}

	#closeDiffsOverCurrent(): void {
		this.#working.staging.close();
		this.commit.closeFile();
		this.comparison.diff.close();
	}

	/** A file shown as it is now belongs to no selection, so left open under
	 *  another file it would come back once that one is closed. */
	#leaveCurrent(): void {
		this.#working.current.close();
	}

	#diffWorkingTree(): DiffWorkingTree {
		const { navigation, staging } = this;
		const working = this.#working;
		return {
			get changes() {
				return working.renderedReads;
			},
			get writes() {
				return working.writes;
			},
			get headCommit() {
				return navigation.headOid;
			},
			beginAction: (path, side) => staging.beginAction(path, side),
		};
	}

	#commitSelection(): CommitSelection {
		return new CommitSelection({
			scheduler: this.view.scheduler,
			repository: this.view.repository,
			options: this.view.options,
			treeView: this.view.treeView,
			loadDetailPanel: this.view.loadDetailPanel,
			onland: () => this.#working.staging.close(),
			onopenfile: (path) => {
				this.#leaveCurrent();
				if (this.commit.diff.path !== path) this.view.review.session.showDiff();
			},
		});
	}

	#commitNavigation(): CommitNavigation {
		const { review, openDetailPane } = this.view;
		return new CommitNavigation({
			commit: this.commit,
			comparison: this.comparison,
			pages: this.view.pages,
			repository: this.view.repository,
			graph: this.view.graph,
			onselect: () => {
				if (review.open) review.session.showDiff();
				else openDetailPane();
			},
			oncompare: openDetailPane,
			onopencompared: () => this.#leaveCurrent(),
			onjump: this.view.onjump,
		});
	}

	#stagingSelection(): StagingSelection {
		return new StagingSelection({
			tree: this.view.workingTree,
			diff: this.#working.staging,
			mergePicks: this.view.mergePicks,
			repository: this.view.repository,
			treeView: this.view.treeView,
			filtered: this.view.filtered,
			onopen: () => {
				this.#leaveCurrent();
				this.navigation.cancelPress();
				this.view.review.session.showDiff();
			},
			onaction: this.view.onlocalwork,
			onreload: () => this.#working.readRenderedAgain(),
			inFront: () => {
				const unmoved = this.navigation.intent();

				return () => unmoved() && this.view.showsFiles();
			},
		});
	}
}
