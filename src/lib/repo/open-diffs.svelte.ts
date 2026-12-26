import type {
	FileDiff,
	FileStatus,
	ReviewSnapshots,
	Thread,
} from "../command-replies.js";
import {
	type DiffLoad,
	type DiffRead,
	readInAnotherMode,
} from "../diff/diff-load.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { ContentMode } from "../files/diff-modes.js";
import type { FileKey } from "../files/file-status.js";
import type { ComparePair, SelectionState } from "../graph/compare-select.js";
import { commentsForView } from "../review/comment-matching.js";
import {
	diffComposerTarget,
	type ReviewComposerTarget,
} from "../review/review-composer.svelte.js";
import type { StagingFile, StagingSide } from "../staging/working-tree-file.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { OpenWorkingFiles } from "./open-working-files.svelte.js";

interface OpenConflict {
	readonly kind: "conflict";
	readonly path: FileKey;
}

export type OpenDiff =
	| {
			readonly kind: "comparison";
			readonly selection: SelectionState;
			readonly path: FileKey;
	  }
	| { readonly kind: "commit"; readonly commit: string; readonly path: FileKey }
	| {
			readonly kind: "working tree";
			readonly side: StagingSide;
			readonly path: FileKey;
	  }
	| OpenConflict
	| { readonly kind: "current file"; readonly path: FileKey };

interface OpenDiffsView {
	readonly comparison: Comparison;
	readonly commit: CommitSelection;
	readonly workingFiles: OpenWorkingFiles;
	readonly contentMode: () => ContentMode;
}

interface OpenFileRead extends DiffRead {
	readonly file: FileDiff | null;
	fullFile(path: FileKey): Promise<FileDiff | null>;
	reread(): Promise<void>;
	close(): void;
}

interface FrontDiff {
	readonly shown: OpenDiff;
	readonly read: OpenFileRead;
}

/** A commit that lacks the file kept open shows as a commit's diff of nothing,
 *  so no open diff is a commit's too. */
export function panelKind(
	shown: Exclude<OpenDiff, OpenConflict> | null,
): PanelDiffKind {
	if (shown?.kind === "working tree") return shown.side;

	return shown?.kind === "current file" ? "current_file" : "commit";
}

function ofWorkingTree({ path, kind }: StagingFile): OpenDiff {
	return kind === "conflicted"
		? { kind: "conflict", path }
		: { kind: "working tree", side: kind, path };
}

export class OpenDiffs implements DiffLoad {
	/** A comparison covers the file it was opened over, and a file of the working
	 *  tree covers the current file under it. */
	readonly #inFront = $derived.by(() => this.#front());
	readonly shown = $derived(this.#inFront?.shown ?? null);
	readonly name = $derived(
		this.shown === null ? null : JSON.stringify(this.shown),
	);
	readonly #read = $derived(this.#inFront?.read ?? null);

	constructor(private readonly view: OpenDiffsView) {}

	get compared(): boolean {
		return this.shown?.kind === "comparison";
	}

	/** A comment on the old side of a rename matches by the new-side path too,
	 *  or shows in the review panel alone. */
	get path(): FileKey | null {
		return this.shown?.path ?? null;
	}

	get open(): boolean {
		return this.shown !== null || this.view.commit.fileInView !== null;
	}

	get file(): FileDiff | null {
		return this.#read?.file ?? null;
	}

	get listed(): FileStatus | null {
		if (this.compared) return this.view.comparison.diff.listed;

		return this.shown?.kind === "commit" ? this.view.commit.diff.listed : null;
	}

	get error() {
		return this.#read?.error ?? null;
	}

	get loading() {
		return this.#read?.loading ?? false;
	}

	get payloadStale(): boolean {
		return (
			this.#read !== null &&
			this.shown?.kind !== "current file" &&
			readInAnotherMode(this.#read, this.view.contentMode())
		);
	}

	get superseded(): boolean {
		const commit = this.view.commit;

		return (
			commit.loadingOid !== null &&
			(this.shown?.kind === "commit" || (this.shown === null && commit.empty))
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
		const kind = this.shown?.kind;
		if (kind === "working tree" || kind === "conflict") {
			return "Uncommitted changes";
		}

		if (kind === "current file") return "Current file";

		return kind === "commit" && this.commitDetail?.is_stash
			? "Stashed changes"
			: null;
	}

	get composerTarget(): ReviewComposerTarget | null {
		const shown = this.shown;
		if (shown?.kind === "comparison" || shown?.kind === "conflict") return null;

		return diffComposerTarget({
			kind: panelKind(shown),
			commitOid: this.view.commit.oid,
			filePath: this.path,
		});
	}

	commentsIn(
		threads: readonly Thread[],
		snapshots: ReviewSnapshots,
	): readonly Thread[] {
		const shown = this.shown;
		if (
			shown === null ||
			shown.kind === "comparison" ||
			shown.kind === "conflict"
		) {
			return [];
		}

		return commentsForView(
			threads,
			{
				kind: panelKind(shown),
				commitOid: this.view.commit.details.detail?.oid ?? null,
				snapshots,
			},
			shown.path,
		);
	}

	async fullFile(path: FileKey): Promise<FileDiff | null> {
		return this.#read === null ? null : this.#read.fullFile(path);
	}

	close() {
		if (this.shown === null || this.shown.kind === "commit") {
			this.view.commit.closeFile();
		} else {
			this.#read?.close();
		}
	}

	async retry() {
		await this.#read?.reread();
	}

	/** Closing a comparison reveals the file underneath without another
	 *  selection, so that file is read again too. */
	rereadAll() {
		const { comparison, commit, workingFiles } = this.view;
		void comparison.diff.reread();
		void commit.diff.reread();
		void workingFiles.staging.reread();
	}

	#front(): FrontDiff | null {
		const { comparison, commit, workingFiles } = this.view;
		const { staging, current } = workingFiles;
		if (comparison.diff.path !== null && comparison.requested !== null) {
			const selection = {
				selectedOid: commit.requestedOid,
				compare: comparison.requested,
			};
			return {
				shown: { kind: "comparison", selection, path: comparison.diff.path },
				read: comparison.diff,
			};
		}

		if (commit.diff.path !== null && commit.oid !== null) {
			return {
				shown: { kind: "commit", commit: commit.oid, path: commit.diff.path },
				read: commit.diff,
			};
		}

		if (staging.selected !== null) {
			return { shown: ofWorkingTree(staging.selected), read: staging };
		}

		if (current.selected !== null) {
			return {
				shown: { kind: "current file", path: current.selected.path },
				read: current,
			};
		}

		return null;
	}
}
