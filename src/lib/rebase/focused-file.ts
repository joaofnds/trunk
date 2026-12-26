import type { PanelDiff } from "../diff/panel-diff.js";
import type { RevisionDetails } from "../diff/revision-details.svelte.js";
import type { RevisionDiff } from "../diff/revision-diff.svelte.js";
import type { FileKey } from "../files/file-status.js";

interface FocusedCommit {
	readonly details: RevisionDetails;
	readonly diff: RevisionDiff<string>;
}

/** The file open in the commit a rebase's plan has focused. */
export class FocusedFile implements PanelDiff {
	readonly kind = "commit";
	readonly comparison = null;
	readonly emptyCommit = false;
	readonly superseded = false;

	constructor(private readonly commit: FocusedCommit) {}

	get path() {
		return this.commit.diff.path;
	}

	get file() {
		return this.commit.diff.file;
	}

	get listed() {
		return this.commit.diff.listed;
	}

	get mode() {
		return this.commit.diff.mode;
	}

	get loading() {
		return this.commit.diff.loading;
	}

	get error() {
		return this.commit.diff.error;
	}

	get commitDetail() {
		return this.commit.details.detail;
	}

	fullFile(path: FileKey) {
		return this.commit.diff.fullFile(path);
	}

	retry() {
		return this.commit.diff.reread();
	}
}
