import type { CommitDetail, FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { comparedSides, type DiffSides, sidesOf } from "../files/diff-sides.js";
import { displayPath, type FileKey, fileKey } from "../files/file-status.js";
import { shownFileOf } from "../files/shown-file.js";
import type { ComparePair } from "../graph/compare-select.js";

interface ShownDiffView {
	repoPath(): string;
	kind(): PanelDiffKind;
	commit(): CommitDetail | null;
	comparison(): ComparePair | null;
	files(): readonly FileDiff[];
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

	readonly file = $derived.by(() => {
		const key = this.view.selectedKey();
		return key === null
			? undefined
			: this.view.files().find((file) => fileKey(file) === key);
	});

	/** A file opened whole shows its content rather than a change, so it has
	 *  none. */
	readonly status = $derived.by(() =>
		this.view.kind() === "current_file" ? null : (this.file?.status ?? null),
	);

	/** Comments and previews store paths as UTF-8 text. */
	readonly byteEscaped = $derived(
		Boolean(this.file?.path_bytes || this.file?.old_path_bytes),
	);

	readonly version = $derived.by(() =>
		this.file
			? shownFileOf(this.sides, this.file, {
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
