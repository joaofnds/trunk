import type { FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { isMarkdownPath } from "../markdown.js";
import type { ContentMode, LayoutMode, RenderMode } from "../types.js";
import { isImagePath } from "./binary-file.js";

export type SourcePane = "hunk" | "full" | "split";

export type DiffPane =
	| SourcePane
	| "placeholder"
	| "empty-commit"
	| "rendered"
	| "image"
	| "error"
	| "loading"
	| "no-changes";

export interface HeldDiff {
	readonly files: readonly FileDiff[];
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

/** What lets a refresh keep content on screen instead of tearing it out for
 *  the length of the fetch. A path selected before its diff arrives is a
 *  selection still in flight rather than a refresh. */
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

/** A thread can follow a commit through an amend that drops its file, and
 *  the jump to it then selects a file the commit's list does not hold. */
function hasNoDiff(
	{ held, kind }: PaneRequest,
	file: FileDiff | undefined,
): boolean {
	if (file) return !isLoaded(file);

	return kind === "commit" && held.selectedPath !== null;
}

/** A commit's file list arrives as one hunkless entry per file before any of
 *  them is fetched. A binary file has no hunks either and is content all the
 *  same. */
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
