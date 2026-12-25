import type { DiffRequestOptions } from "../command-arguments.js";
import type {
	FileDiff,
	FileStatus,
	ReviewSnapshots,
	Thread,
} from "../command-replies.js";
import { type DiffLoad, readInAnotherMode } from "../diff/diff-load.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { ContentMode } from "../files/diff-modes.js";
import type { FileKey } from "../files/file-status.js";
import type { ComparePair, SelectionState } from "../graph/compare-select.js";
import { commentsForView } from "../review/comment-matching.js";
import {
	diffComposerTarget,
	type ReviewComposerTarget,
} from "../review/review-composer.svelte.js";
import type { StagingFile } from "../staging/working-tree-file.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { OpenWorkingFiles } from "./open-working-files.svelte.js";

export type ShownDiff =
	| {
			readonly kind: "comparison";
			readonly selection: SelectionState;
			readonly path: FileKey;
	  }
	| { readonly kind: "commit"; readonly commit: string; readonly path: FileKey }
	| { readonly kind: "working tree"; readonly selection: StagingFile }
	| { readonly kind: "current file"; readonly path: FileKey };

interface OpenDiffsView {
	readonly comparison: Comparison;
	readonly commit: CommitSelection<unknown>;
	readonly workingFiles: OpenWorkingFiles;
	readonly contentMode: () => ContentMode;
	readonly options: () => DiffRequestOptions;
}

export class OpenDiffs implements DiffLoad {
	readonly #revision = $derived.by(() => {
		const { comparison, commit } = this.view;
		if (comparison.diff.path !== null) return comparison.diff;

		return commit.diff.path === null ? null : commit.diff;
	});
	readonly #live = $derived.by(() => {
		const { staging, current } = this.view.workingFiles;

		return staging.selected === null ? current : staging;
	});
	readonly #source = $derived(this.#revision ?? this.#live);
	readonly shown = $derived.by(() => this.#shown());
	readonly name = $derived(
		this.shown === null ? null : JSON.stringify(this.shown),
	);

	constructor(private readonly view: OpenDiffsView) {}

	get compared(): boolean {
		return this.view.comparison.diff.path !== null;
	}

	/** A comment on the old side of a rename matches by the new-side path too,
	 *  or shows in the review panel alone. */
	get path(): FileKey | null {
		return this.#revision?.path ?? this.#live.selected?.path ?? null;
	}

	get open(): boolean {
		return this.path !== null || this.view.commit.fileInView !== null;
	}

	get file(): FileDiff | null {
		return this.#source.file;
	}

	/** The open file as its revision's list names it. The working tree's file
	 *  is in no such list. */
	get listed(): FileStatus | null {
		return this.#revision?.listed ?? null;
	}

	get kind(): PanelDiffKind {
		const { staging, current } = this.view.workingFiles;
		if (this.#revision !== null || staging.selected?.kind === "conflicted") {
			return "commit";
		}
		if (staging.selected !== null) return staging.selected.kind;

		return current.selected === null ? "commit" : "current_file";
	}

	get error() {
		return this.#source.error;
	}

	get loading() {
		return this.#source.loading;
	}

	/** A current file is always whole, so it never waits for another shape. */
	get payloadStale(): boolean {
		return (
			(this.#revision !== null ||
				this.view.workingFiles.staging.selected !== null) &&
			readInAnotherMode(this.#source, this.view.contentMode())
		);
	}

	get superseded(): boolean {
		const commit = this.view.commit;

		return (
			commit.loadingOid !== null &&
			!this.compared &&
			(commit.diff.path !== null || commit.empty)
		);
	}

	get commitDetail() {
		const { comparison, commit } = this.view;

		return this.compared ? comparison.details.detail : commit.details.detail;
	}

	get comparison(): ComparePair | null {
		return this.compared ? this.view.comparison.details.pair : null;
	}

	get uncommittedLabel(): string | null {
		if (this.shown?.kind === "working tree") return "Uncommitted changes";
		if (this.shown?.kind === "current file") return "Current file";
		if (this.shown?.kind === "commit" && this.commitDetail?.is_stash) {
			return "Stashed changes";
		}

		return null;
	}

	get composerTarget(): ReviewComposerTarget | null {
		if (this.compared) return null;

		return diffComposerTarget({
			kind: this.kind,
			commitOid: this.view.commit.oid,
			filePath: this.path,
		});
	}

	commentsIn(
		threads: readonly Thread[],
		snapshots: ReviewSnapshots,
	): readonly Thread[] {
		if (this.path === null || this.compared) return [];

		return commentsForView(
			threads,
			{
				kind: this.kind,
				commitOid: this.view.commit.details.detail?.oid ?? null,
				snapshots,
			},
			this.path,
		);
	}

	async fullFile(path: FileKey): Promise<FileDiff | null> {
		const options = this.view.options();
		if (this.#revision?.path === path) {
			return this.#revision.fullFile(path, options);
		}
		if (this.view.workingFiles.staging.selected?.path === path) {
			return this.view.workingFiles.staging.fullFile(options);
		}

		return null;
	}

	close() {
		const { comparison, commit } = this.view;
		const { staging, current } = this.view.workingFiles;
		if (this.#revision === comparison.diff) comparison.diff.close();
		else if (this.#revision !== null) commit.closeFile();
		else if (staging.selected !== null) staging.close();
		else if (current.selected === null) commit.closeFile();
		else current.close();
	}

	async retry() {
		const revision = this.#revision;
		if (revision === null) await this.#live.reload();
		else await revision.reread(this.view.options());
	}

	/** Closing a comparison reveals the file underneath without another
	 *  selection, so that file needs `options` too. */
	reloadAll(options: DiffRequestOptions) {
		const { comparison, commit, workingFiles } = this.view;
		void comparison.diff.reread(options);
		void commit.diff.reread(options);
		void workingFiles.staging.reload(options);
	}

	#shown(): ShownDiff | null {
		const { comparison, commit } = this.view;
		const { staging, current } = this.view.workingFiles;
		if (comparison.diff.path !== null && comparison.requested !== null) {
			return {
				kind: "comparison",
				selection: {
					selectedOid: commit.requestedOid,
					compare: comparison.requested,
				},
				path: comparison.diff.path,
			};
		}
		if (commit.diff.path !== null && commit.oid !== null) {
			return { kind: "commit", commit: commit.oid, path: commit.diff.path };
		}
		if (staging.selected !== null) {
			return { kind: "working tree", selection: staging.selected };
		}
		if (current.selected !== null) {
			return { kind: "current file", path: current.selected.path };
		}

		return null;
	}
}
