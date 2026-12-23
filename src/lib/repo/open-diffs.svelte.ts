import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff, ReviewSnapshots, Thread } from "../command-replies.js";
import type { FileKey } from "../files/file-status.js";
import {
	commentsForView,
	type PanelDiffKind,
} from "../review/comment-matching.js";
import type { ReviewComposerTarget } from "../review/review-composer.svelte.js";
import type { ContentMode } from "../types.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { SelectionState } from "./compare-select.js";
import type { Comparison } from "./comparison.svelte.js";
import type { OpenWorkingFiles } from "./open-working-files.svelte.js";
import type { StagingFile } from "./working-tree-file.js";

/** The diff the center shows, by what opens it again. */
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

/**
 * The files open in the center, one from each place a file opens from, and the
 * one of them on show: a comparison's covers a commit's, which covers one of the
 * working tree's. Closing one shows the next again.
 */
export class OpenDiffs {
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
	/** Tells one diff from another, whatever it holds. */
	readonly name = $derived(
		this.shown === null ? null : JSON.stringify(this.shown),
	);

	constructor(private readonly view: OpenDiffsView) {}

	get compared(): boolean {
		return this.view.comparison.diff.path !== null;
	}

	/** The new-side path of the file on show. A comment on the old side of a
	 *  rename matches by it too, or shows in the review panel alone. */
	get path(): FileKey | null {
		return this.#revision?.path ?? this.#live.selected?.path ?? null;
	}

	/** Whether the center shows a diff, the gap while the next commit is read and
	 *  a commit with no file included. */
	get open(): boolean {
		return this.path !== null || this.view.commit.fileInView !== null;
	}

	get files(): FileDiff[] {
		return this.#revision?.shown ?? this.#live.files;
	}

	get kind(): PanelDiffKind {
		const { staging, current } = this.view.workingFiles;
		if (this.#revision !== null || staging.selected?.kind === "conflicted")
			return "commit";
		if (staging.selected !== null) return staging.selected.kind;

		return current.selected === null ? "commit" : "current_file";
	}

	get error() {
		return this.#source.error;
	}

	get loading() {
		return this.#source.loading;
	}

	/** Whether the lines held answer another content mode than the one asked for.
	 *  They are the wrong shape rather than merely old, so the viewer hides them
	 *  through the fetch. A current file is always whole, so it never waits. */
	get payloadStale(): boolean {
		return (
			(this.#revision !== null ||
				this.view.workingFiles.staging.selected !== null) &&
			!this.error &&
			this.#source.mode !== this.view.contentMode()
		);
	}

	/** Whether the details pane speaks of a newer commit than the diff on show,
	 *  since the read of that commit has gone on for long enough to say so. The
	 *  diff then says it is loading as well. */
	get superseded(): boolean {
		const { commit } = this.view;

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

	get compareBaseOid() {
		return this.compared
			? this.view.comparison.details.pair?.baseOid
			: undefined;
	}

	/** What the diff on show holds that no commit does, as its history names it. */
	get uncommittedLabel(): string | null {
		if (this.shown?.kind === "working tree") return "Uncommitted changes";
		if (this.shown?.kind === "current file") return "Current file";
		if (this.shown?.kind === "commit" && this.commitDetail?.is_stash)
			return "Stashed changes";

		return null;
	}

	get composerTarget(): ReviewComposerTarget {
		const { kind, path: filePath } = this;
		if (kind !== "commit")
			return {
				context: "normal",
				kind,
				commitOid: null,
				compareBaseOid: null,
				filePath,
			};

		const pair = this.compared ? this.view.comparison.details.pair : null;
		return {
			context: "normal",
			kind,
			commitOid: this.compared
				? (pair?.targetOid ?? null)
				: this.view.commit.oid,
			compareBaseOid: pair?.baseOid ?? null,
			filePath,
		};
	}

	/** The comments of `threads` on the file on show. A comparison takes none. */
	commentsIn(threads: Thread[], snapshots: ReviewSnapshots): Thread[] {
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

	/** The file on show read whole, for a comment on all of it. */
	async fullFile(path: FileKey): Promise<FileDiff | null> {
		const options = this.view.options();
		if (this.#revision?.path === path)
			return this.#revision.fullFile(path, options);
		if (this.view.workingFiles.staging.selected?.path === path)
			return this.view.workingFiles.staging.fullFile(options);

		return null;
	}

	close() {
		const { comparison, commit } = this.view;
		const { staging, current } = this.view.workingFiles;
		if (this.#revision === comparison.diff) comparison.diff.close();
		else if (this.#revision !== null) commit.closeFile();
		else if (staging.selected !== null) staging.close();
		else if (current.selected !== null) current.close();
		else commit.closeFile();
	}

	/** Reads the diff on show again. */
	async retry() {
		const revision = this.#revision;
		if (revision === null || revision.path === null) await this.#live.reload();
		else await revision.reload(revision.path, this.view.options());
	}

	/** Reads every open diff `options` change. Closing a comparison reveals the
	 *  file underneath without another selection, so that file needs them too. */
	reloadAll(options: DiffRequestOptions) {
		const { comparison, commit, workingFiles } = this.view;
		for (const diff of [comparison.diff, commit.diff])
			if (diff.path !== null) void diff.reload(diff.path, options);

		void workingFiles.staging.reload(options);
	}

	#shown(): ShownDiff | null {
		const { comparison, commit } = this.view;
		const { staging, current } = this.view.workingFiles;
		if (comparison.diff.path !== null && comparison.requested !== null)
			return {
				kind: "comparison",
				selection: {
					selectedOid: commit.requestedOid,
					compare: comparison.requested,
				},
				path: comparison.diff.path,
			};
		if (commit.diff.path !== null && commit.oid !== null)
			return { kind: "commit", commit: commit.oid, path: commit.diff.path };
		if (staging.selected !== null)
			return { kind: "working tree", selection: staging.selected };
		if (current.selected !== null)
			return { kind: "current file", path: current.selected.path };

		return null;
	}
}
