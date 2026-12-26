import { type FileKey, pathKey } from "../files/file-status.js";
import type { SelectionState } from "../graph/compare-select.js";
import type { ReviewComposerTarget } from "../review/review-composer.svelte.js";
import type { ReviewSession } from "../review/review-session.svelte.js";
import type { StagingSelection } from "../staging/staging-selection.svelte.js";
import type { CommitNavigation } from "./commit-navigation.svelte.js";
import type { CommitSelection } from "./commit-selection.svelte.js";
import type { Comparison } from "./comparison.svelte.js";
import type { OpenDiff } from "./open-diffs.svelte.js";
import type { OpenWorkingFiles } from "./open-working-files.svelte.js";

interface FileOpeningView {
	readonly navigation: CommitNavigation;
	readonly commit: CommitSelection;
	readonly comparison: Comparison;
	readonly staging: StagingSelection;
	readonly workingFiles: OpenWorkingFiles;
	readonly session: ReviewSession;
	readonly onopencurrent: () => void;
}

export class FileOpening {
	constructor(private readonly view: FileOpeningView) {}

	readonly current = async (path: FileKey): Promise<void> => {
		const { navigation, session } = this.view;
		navigation.cancelPress();
		this.view.onopencurrent();
		const read = this.view.workingFiles.current.open({ path });
		this.#closeDiffsOverCurrent();
		session.showDiff();

		await read;
	};

	async again(diff: OpenDiff | null, selection: SelectionState): Promise<void> {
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
				await this.#ofCommit(diff.commit, diff.path);
				return;
			case "working tree":
				if (await this.#showAlone(selection)) {
					await staging.open(diff.path, diff.side);
				}
				return;
			case "conflict":
				if (await this.#showAlone(selection)) {
					await staging.open(diff.path, "conflicted");
				}
				return;
			case "current file":
				if (await this.#showAlone(selection)) await this.current(diff.path);
		}
	}

	closeAll(): void {
		this.#closeDiffsOverCurrent();
		this.view.workingFiles.current.close();
	}

	readonly commented = async (target: ReviewComposerTarget): Promise<void> => {
		const { context, kind, commitOid, filePath } = target;
		if (context !== "normal" || !filePath) {
			throw new Error("The saved comment view cannot be restored.");
		}

		const path = pathKey(filePath);
		if (kind === "commit") {
			await this.#ofCommit(commitOid, path);
		} else if (kind === "staged" || kind === "unstaged") {
			await this.view.staging.open(path, kind);
		} else {
			await this.current(path);
		}
	};

	#ofCommit(oid: string, path: FileKey): Promise<void> {
		const navigation = this.view.navigation;

		return navigation.select(oid, { open: () => navigation.openFileAt(path) });
	}

	async #showAlone(selection: SelectionState): Promise<boolean> {
		this.closeAll();
		const shown = this.view.navigation.show(selection);
		const isCurrent = this.view.navigation.intent();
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
