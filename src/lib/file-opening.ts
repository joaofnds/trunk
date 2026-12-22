import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { LiveFileDiff } from "./live-file-diff.svelte.js";
import type { ShownDiff } from "./open-diffs.svelte.js";
import type { ReviewComposerTarget } from "./review-composer.svelte.js";
import type { ReviewSessionManager } from "./review-session.svelte.js";
import type { StagingSelection } from "./staging-selection.svelte.js";
import type { CurrentFile, StagingFile } from "./working-tree-file.js";

interface FileOpeningView {
	readonly navigation: CommitNavigation;
	readonly commit: CommitSelection<unknown>;
	readonly comparison: Comparison;
	readonly staging: StagingSelection;
	readonly stagingDiff: LiveFileDiff<StagingFile>;
	readonly current: LiveFileDiff<CurrentFile>;
	readonly session: ReviewSessionManager;
	/** Told that a current file is about to open. */
	readonly onopencurrent: () => void;
}

/** Opens a file in the center by what names it, wherever that file comes from. */
export class FileOpening {
	constructor(private readonly view: FileOpeningView) {}

	/** Opens `path` as the working tree holds it. */
	readonly current = async (path: string): Promise<void> => {
		const { navigation, commit, comparison, stagingDiff, session } = this.view;
		navigation.cancelPress();
		this.view.onopencurrent();
		const read = this.view.current.open({ path });
		stagingDiff.close();
		commit.closeFile();
		comparison.diff.close();
		if (session.state.reviewActive) session.showDiff();

		await read;
	};

	/** Opens a diff the reader left, with the commit or comparison it was of. */
	async again(diff: ShownDiff): Promise<void> {
		const { navigation, staging } = this.view;
		switch (diff.kind) {
			case "comparison":
				await navigation.show(diff.selection);
				await navigation.openComparedFile(diff.path);
				return;
			case "commit":
				await navigation.select(diff.commit, {
					open: () => navigation.openFileAt(diff.path),
				});
				return;
			case "working tree":
				await staging.open(diff.selection.path, diff.selection.kind);
				return;
			case "current file":
				await this.current(diff.path);
		}
	}

	/** Opens the file a saved comment was being written on. */
	readonly commented = async (target: ReviewComposerTarget): Promise<void> => {
		const { context, kind, commitOid, filePath } = target;
		if (context !== "normal" || !filePath)
			throw new Error("The saved comment view cannot be restored.");

		if (kind === "commit" && commitOid) {
			await this.view.navigation.select(commitOid);
			await this.view.commit.openFile(filePath);
		} else if (kind === "staged" || kind === "unstaged") {
			await this.view.staging.open(filePath, kind);
		} else {
			await this.current(filePath);
		}
	};
}
