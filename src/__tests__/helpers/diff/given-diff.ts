import type { PanelDiff } from "../../../lib/diff/panel-diff.js";
import type { ContentMode } from "../../../lib/files/diff-modes.js";
import { fileKey } from "../../../lib/files/file-status.js";

interface GivenDiffView {
	readonly given: () => Partial<PanelDiff>;
	readonly contentMode: () => ContentMode;
}

/** A commit's diff of the file given, read in the mode on show, but for the
 *  parts a test gives. */
export class GivenDiff implements PanelDiff {
	constructor(private readonly view: GivenDiffView) {}

	get kind() {
		return this.view.given().kind ?? "commit";
	}

	get path() {
		const { path, file } = this.view.given();

		return path === undefined && file ? fileKey(file) : (path ?? null);
	}

	get file() {
		return this.view.given().file ?? null;
	}

	get listed() {
		return this.view.given().listed ?? null;
	}

	get mode() {
		const mode = this.view.given().mode;

		return mode === undefined ? this.view.contentMode() : mode;
	}

	get commitDetail() {
		return this.view.given().commitDetail ?? null;
	}

	get comparison() {
		return this.view.given().comparison ?? null;
	}

	get emptyCommit() {
		return this.view.given().emptyCommit ?? false;
	}

	get loading() {
		return this.view.given().loading ?? false;
	}

	get error() {
		return this.view.given().error ?? null;
	}

	get superseded() {
		return this.view.given().superseded ?? false;
	}

	get fullFile() {
		return this.view.given().fullFile ?? null;
	}

	retry() {
		this.view.given().retry?.();
	}
}
