import type { FileDiff } from "../command-replies.js";
import { isMarkdownPath } from "../markdown.js";
import type { PanelDiffKind } from "../review/comment-matching.js";
import type { ContentMode, LayoutMode, RenderMode } from "../types.js";
import { isImagePath } from "./binary-file.js";

/** A layout of a diff's source lines. */
export type SourcePane = "hunk" | "full" | "split";

/** What a diff viewer draws. */
export type DiffPane =
	| SourcePane
	| "placeholder"
	| "empty-commit"
	| "rendered"
	| "image"
	| "error"
	| "loading"
	| "no-changes";

/** The diff a viewer was last given. */
export interface HeldDiff {
	readonly files: readonly FileDiff[];
	/** Whether the diff is of a commit that is on show. */
	readonly ofCommit: boolean;
	/** The path of the file on show, or null when the diff shows several. */
	readonly selectedPath: string | null;
	/** What was given has the shape of a content mode nobody wants any more. */
	readonly stale: boolean;
}

export interface PaneRequest {
	readonly held: HeldDiff;
	readonly kind: PanelDiffKind;
	/** The window has come to speak of another commit than the one held. */
	readonly superseded: boolean;
	readonly loading: boolean;
	readonly failed: boolean;
	readonly emptyCommit: boolean;
	readonly contentMode: ContentMode;
	readonly layoutMode: LayoutMode;
	readonly renderMode: RenderMode;
}

/** What the viewer draws, in the order the cases take precedence. */
export function paneOf(request: PaneRequest): DiffPane {
	const { held, loading, failed } = request;
	const refreshing = loading || held.stale;
	const file = selectedFile(held);
	if (request.superseded) return "loading";
	if (holdsNothing(held) && !refreshing && !failed) return "placeholder";
	if (request.emptyCommit) return "empty-commit";
	if (request.renderMode === "rendered" && file && isMarkdownPath(file.path))
		return "rendered";
	if (failed) return "error";
	if (refreshing && !holdsContent(held)) return "loading";
	if (hasNoDiff(request, file)) return "no-changes";
	if (file && drawsAsImage(file)) return "image";

	return sourcePane(request);
}

/**
 * Whether the viewer holds content that answers what is asked for, which is
 * what lets a refresh keep it on screen instead of tearing it out for the
 * length of the fetch. A path selected before its diff arrives is a selection
 * still in flight rather than a refresh. A commit view selects no single path,
 * so the whole list is its content.
 */
export function holdsContent(held: HeldDiff): boolean {
	if (held.stale) return false;
	if (held.selectedPath === null) return !holdsNothing(held);

	const file = selectedFile(held);
	return file !== undefined && isLoaded(file);
}

export function isSourcePane(pane: DiffPane): pane is SourcePane {
	return pane === "hunk" || pane === "full" || pane === "split";
}

export function selectedFile({
	files,
	selectedPath,
}: Pick<HeldDiff, "files" | "selectedPath">): FileDiff | undefined {
	return files.find((file) => file.path === selectedPath);
}

function holdsNothing({ files, ofCommit }: HeldDiff): boolean {
	return files.length === 0 && !ofCommit;
}

/** Whether the file on show has no diff to draw. A thread can follow a commit
 *  through an amend that drops its file, and the jump to it then selects a file
 *  the commit's list does not hold. */
function hasNoDiff(
	{ held, kind }: PaneRequest,
	file: FileDiff | undefined,
): boolean {
	if (file) return !isLoaded(file);

	return kind === "commit" && held.selectedPath !== null;
}

/** Whether the file's diff has arrived. A commit's file list arrives as one
 *  hunkless entry per file before any of them is fetched. A binary file has no
 *  hunks either and is content all the same. */
function isLoaded(file: FileDiff): boolean {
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
