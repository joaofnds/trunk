import { type FileKey, pathKey } from "../files/file-status.js";
import type { SelectionState } from "../graph/compare-select.js";
import type { ReviewComposerTarget } from "../review/review-composer.svelte.js";
import type { ReviewSessionManager } from "../review/review-session.svelte.js";
import type { StagingSelection } from "../staging/staging-selection.svelte.js";
import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { ShownDiff } from "./open-diffs.svelte.js";
import type { OpenWorkingFiles } from "./open-working-files.svelte.js";

interface FileOpeningView {
	readonly navigation: CommitNavigation;
	readonly commit: CommitSelection<unknown>;
	readonly comparison: Comparison;
	readonly staging: StagingSelection;
	readonly workingFiles: OpenWorkingFiles;
	readonly session: ReviewSessionManager;
	/** Told that a current file is about to open. */
	readonly onopencurrent: () => void;
}

/** Opens a file in the center by what names it, wherever that file comes from. */
export class FileOpening {
	constructor(private readonly view: FileOpeningView) {}

	/** Opens `path` as the working tree holds it. */
	readonly current = async (path: FileKey): Promise<void> => {
		const { navigation, session } = this.view;
		navigation.cancelPress();
		this.view.onopencurrent();
		const read = this.view.workingFiles.current.open({ path });
		this.#closeDiffsOverCurrent();
		if (session.state.reviewActive) session.showDiff();

		await read;
	};

	/** Opens a diff the reader left, with the commit or comparison selected then,
	 *  or that selection alone where no diff was open. */
	async again(
		diff: ShownDiff | null,
		selection: SelectionState,
	): Promise<void> {
		const { navigation, staging } = this.view;
		if (diff === null) {
			await this.#showAlone(selection);
			return;
		}

		switch (diff.kind) {
			case "comparison":
				await navigation.showComparedFile(selection, diff.path);
				return;
			case "commit":
				await navigation.select(diff.commit, {
					open: () => navigation.openFileAt(diff.path),
				});
				return;
			case "working tree":
				if (await this.#showAlone(selection))
					await staging.open(diff.selection.path, diff.selection.kind);
				return;
			case "current file":
				if (await this.#showAlone(selection)) await this.current(diff.path);
		}
	}

	/** Closes every open diff, so none shows from under another. */
	closeAll(): void {
		this.#closeDiffsOverCurrent();
		this.view.workingFiles.current.close();
	}

	/** Opens the file a saved comment was being written on. */
	readonly commented = async (target: ReviewComposerTarget): Promise<void> => {
		const { context, kind, commitOid, filePath } = target;
		if (context !== "normal" || !filePath)
			throw new Error("The saved comment view cannot be restored.");

		const path = pathKey(filePath);
		if (kind === "commit" && commitOid) {
			await this.view.navigation.select(commitOid);
			await this.view.commit.openFile(path);
		} else if (kind === "staged" || kind === "unstaged") {
			await this.view.staging.open(path, kind);
		} else {
			await this.current(path);
		}
	};

	/** Selects what `selection` holds with no diff open, and answers whether
	 *  nothing else was pressed meanwhile. */
	async #showAlone(selection: SelectionState): Promise<boolean> {
		const { navigation } = this.view;
		this.closeAll();
		const shown = navigation.show(selection);
		const isCurrent = navigation.intent();
		await shown;

		return isCurrent();
	}

	#closeDiffsOverCurrent(): void {
		const { commit, comparison, workingFiles } = this.view;
		workingFiles.staging.close();
		commit.closeFile();
		comparison.diff.close();
	}
}
