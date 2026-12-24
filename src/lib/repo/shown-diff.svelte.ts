import type { CommitDetail, FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { type DiffSides, sidesOf } from "../files/diff-sides.js";
import { displayPath, type FileKey, fileKey } from "../files/file-status.js";
import { shownFileOf } from "../files/shown-file.js";

interface ShownDiffView {
	repoPath(): string;
	kind(): PanelDiffKind;
	commit(): CommitDetail | null;
	compareBaseOid(): string | null | undefined;
	files(): readonly FileDiff[];
	selectedKey(): FileKey | null;
}

export class ShownDiff {
	readonly sides: DiffSides = $derived.by(() =>
		sidesOf({
			kind: this.view.kind(),
			commit: this.view.commit(),
			compareBaseOid: this.view.compareBaseOid(),
		}),
	);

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
						this.view.kind() === "commit" && this.view.compareBaseOid() == null,
				})
			: null,
	);

	readonly subject = $derived.by(() => {
		const kind = this.view.kind();
		return JSON.stringify([
			this.view.repoPath(),
			kind,
			this.view.selectedKey(),
			kind === "commit" ? this.view.commit()?.oid : null,
			{ compareBaseOid: this.view.compareBaseOid() },
		]);
	});

	constructor(private readonly view: ShownDiffView) {}
}
