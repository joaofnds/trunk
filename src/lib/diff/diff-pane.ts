import type { FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type {
	ContentMode,
	LayoutMode,
	RenderMode,
} from "../files/diff-modes.js";
import type { ChangedFile } from "../files/shown-file.js";
import { isMarkdownPath } from "../markdown.js";
import { isImagePath } from "./binary-file.js";

type SourcePane = "hunk" | "full" | "split";

type DiffPane =
	| SourcePane
	| "placeholder"
	| "empty-commit"
	| "rendered"
	| "image"
	| "error"
	| "loading"
	| "no-changes"
	| "blank";

export interface HeldDiff {
	readonly file: FileDiff | null;
	/** A revision's file has its name before its diff arrives. */
	readonly named: ChangedFile | null;
	readonly ofCommit: boolean;
	readonly selectedPath: string | null;
	readonly stale: boolean;
}

export interface PaneRequest {
	readonly held: HeldDiff;
	readonly kind: PanelDiffKind;
	readonly superseded: boolean;
	readonly loading: boolean;
	readonly failed: boolean;
	readonly emptyCommit: boolean;
	readonly contentMode: ContentMode;
	readonly layoutMode: LayoutMode;
	readonly renderMode: RenderMode;
}

export function paneOf(request: PaneRequest): DiffPane {
	const { held, loading, failed } = request;
	const file = held.file;
	const refreshing = loading || held.stale;
	if (request.superseded) return "loading";
	if (file === null && !held.ofCommit && !refreshing && !failed) {
		return "placeholder";
	}
	if (request.emptyCommit) return "empty-commit";
	if (rendersDocument(request)) return "rendered";
	if (failed) return "error";
	if (refreshing && !holdsContent(held)) return "loading";
	if (hasNoDiff(request)) return "no-changes";
	if (file === null) return "blank";
	if (drawsAsImage(file)) return "image";

	return sourcePane(request);
}

/** A document reads its own content, so it needs only the file's name. */
function rendersDocument({ renderMode, held }: PaneRequest): boolean {
	return (
		renderMode === "rendered" &&
		held.named !== null &&
		isMarkdownPath(held.named.path)
	);
}

/** What lets a refresh keep content on screen instead of tearing it out for
 *  the length of the fetch. A path selected before its diff arrives is a
 *  selection still in flight rather than a refresh. */
export function holdsContent(held: HeldDiff): boolean {
	return !held.stale && held.file !== null && hasContent(held.file);
}

export function isSourcePane(pane: DiffPane): pane is SourcePane {
	return pane === "hunk" || pane === "full" || pane === "split";
}

/** A thread can follow a commit through an amend that drops its file, and
 *  the jump to it then selects a file the commit's list does not hold. */
function hasNoDiff({ held, kind }: PaneRequest): boolean {
	if (held.file) return !hasContent(held.file);

	return kind === "commit" && held.selectedPath !== null;
}

/** A rename or a mode change alone leaves a text file's diff with no hunks. */
function hasContent(file: FileDiff): boolean {
	return file.hunks.length > 0 || file.is_binary;
}

/** An image is read by its path as text, which a path that is no UTF-8 cannot
 *  be. */
function drawsAsImage(file: FileDiff): boolean {
	return (
		file.is_binary &&
		!file.path_bytes &&
		!file.old_path_bytes &&
		isImagePath(file.path)
	);
}

function sourcePane({ layoutMode, contentMode }: PaneRequest): SourcePane {
	if (layoutMode === "split") return "split";

	return contentMode === "hunk" ? "hunk" : "full";
}
