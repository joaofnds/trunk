import type { CommitDetail, FileDiff, FileStatus } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { comparedSides, type DiffSides, sidesOf } from "../files/diff-sides.js";
import { displayPath, type FileKey } from "../files/file-status.js";
import {
	type ChangedFile,
	changedFileOf,
	shownFileOf,
} from "../files/shown-file.js";
import type { ComparePair } from "../graph/compare-select.js";

interface ShownDiffView {
	repoPath(): string;
	kind(): PanelDiffKind;
	commit(): CommitDetail | null;
	comparison(): ComparePair | null;
	file(): FileDiff | null;
	listed(): FileStatus | null;
	selectedKey(): FileKey | null;
}

export class ShownDiff {
	readonly sides: DiffSides = $derived.by(() => {
		const comparison = this.view.comparison();
		return comparison === null
			? sidesOf({ kind: this.view.kind(), commit: this.view.commit() })
			: comparedSides(comparison);
	});

	readonly path = $derived.by(() => {
		const key = this.view.selectedKey();
		return key === null ? null : displayPath(key);
	});

	readonly file = $derived.by(() => this.view.file());

	/** The file by its paths and status, which a revision's list tells before
	 *  its diff arrives. */
	readonly named = $derived.by((): ChangedFile | null =>
		this.file === null ? this.view.listed() : changedFileOf(this.file),
	);

	/** A file opened whole shows its content rather than a change, so it has
	 *  none. */
	readonly status = $derived.by(() =>
		this.view.kind() === "current_file" ? null : (this.named?.status ?? null),
	);

	/** Comments and previews store paths as UTF-8 text. */
	readonly byteEscaped = $derived(
		Boolean(this.named?.path_bytes || this.named?.old_path_bytes),
	);

	readonly version = $derived.by(() =>
		this.named
			? shownFileOf(this.sides, this.named, {
					ofCommit:
						this.view.kind() === "commit" && this.view.comparison() === null,
				})
			: null,
	);

	readonly subject = $derived.by(() =>
		JSON.stringify([
			this.view.repoPath(),
			this.view.kind(),
			this.view.selectedKey(),
			this.sides,
		]),
	);

	constructor(private readonly view: ShownDiffView) {}
}
