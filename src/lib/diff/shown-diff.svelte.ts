import type { ContentMode } from "../files/diff-modes.js";
import { comparedSides, type DiffSides, sidesOf } from "../files/diff-sides.js";
import { displayPath } from "../files/file-status.js";
import { type ChangedFile, shownFileOf } from "../files/shown-file.js";
import type { PanelDiff } from "./panel-diff.js";

interface ShownDiffView {
	repoPath(): string;
	diff(): PanelDiff;
	contentMode(): ContentMode;
}

export class ShownDiff {
	readonly kind = $derived.by(() => this.view.diff().kind);

	readonly sides: DiffSides = $derived.by(() => {
		const { comparison, commitDetail } = this.view.diff();
		return comparison === null
			? sidesOf({ kind: this.kind, commit: commitDetail })
			: comparedSides(comparison);
	});

	readonly path = $derived.by(() => {
		const key = this.view.diff().path;
		return key === null ? null : displayPath(key);
	});

	readonly file = $derived.by(() => this.view.diff().file);

	/** The lines held are the wrong shape rather than merely old, so the viewer
	 *  hides them through the fetch. A file opened whole has one shape. */
	readonly stale = $derived.by(() => {
		if (this.file === null || this.kind === "current_file") return false;

		return this.view.diff().mode !== this.view.contentMode();
	});

	readonly named = $derived.by(
		(): ChangedFile | null => this.file ?? this.view.diff().listed,
	);

	/** A file opened whole shows its content rather than a change, so it has
	 *  none. */
	readonly status = $derived.by(() =>
		this.kind === "current_file" ? null : (this.named?.status ?? null),
	);

	/** Comments and previews store paths as UTF-8 text. */
	readonly byteEscaped = $derived(
		Boolean(this.named?.path_bytes || this.named?.old_path_bytes),
	);

	readonly version = $derived.by(() =>
		this.named
			? shownFileOf(this.sides, this.named, {
					ofCommit:
						this.kind === "commit" && this.view.diff().comparison === null,
				})
			: null,
	);

	readonly subject = $derived.by(() =>
		JSON.stringify([
			this.view.repoPath(),
			this.kind,
			this.view.diff().path,
			this.sides,
		]),
	);

	constructor(private readonly view: ShownDiffView) {}
}
