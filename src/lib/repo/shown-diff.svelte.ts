import type { CommitDetail, FileDiff } from "../command-replies.js";
import { type DiffSides, sidesOf } from "../diff/diff-sides.js";
import { displayPath, type FileKey, fileKey } from "../files/file-status.js";
import { shownFileOf } from "../files/shown-file.js";
import type { PanelDiffKind } from "../review/comment-matching.js";

interface ShownDiffView {
	repoPath(): string;
	kind(): PanelDiffKind;
	/** The commit on show, or null for the user's own changes. */
	commit(): CommitDetail | null;
	/** What a comparison starts from, undefined outside one. */
	compareBaseOid(): string | null | undefined;
	/** The files as they were loaded. */
	files(): readonly FileDiff[];
	/** The key of the file on show, or null when the diff shows several. */
	selectedKey(): FileKey | null;
}

/** What a diff panel shows: the versions compared, and the file it is open at.
 *  Construct during component initialisation. */
export class ShownDiff {
	readonly sides: DiffSides = $derived.by(() =>
		sidesOf({
			kind: this.view.kind(),
			commit: this.view.commit(),
			compareBaseOid: this.view.compareBaseOid(),
		}),
	);

	/** The path of the file on show, or null when the diff shows several. */
	readonly path = $derived.by(() => {
		const key = this.view.selectedKey();
		return key === null ? null : displayPath(key);
	});

	/** The file on show, or undefined until its diff is loaded. */
	readonly file = $derived.by(() => {
		const key = this.view.selectedKey();
		return key === null
			? undefined
			: this.view.files().find((file) => fileKey(file) === key);
	});

	/** What the change did to the file. A file opened whole shows its content
	 *  rather than a change, so it has none. */
	readonly status = $derived.by(() =>
		this.view.kind() === "current_file" ? null : (this.file?.status ?? null),
	);

	/** Whether the file's name is no UTF-8 text, which comments and previews
	 *  store paths as. */
	readonly byteEscaped = $derived(
		Boolean(this.file?.path_bytes || this.file?.old_path_bytes),
	);

	/** The version of the file a press for its history starts from. */
	readonly version = $derived.by(() =>
		this.file
			? shownFileOf(this.sides, this.file, {
					ofCommit:
						this.view.kind() === "commit" && this.view.compareBaseOid() == null,
				})
			: null,
	);

	/** What the diff is of, as one value. */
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
