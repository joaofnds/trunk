import type { RevSpec } from "./command-arguments.js";
import type { MarkdownDiff } from "./command-replies.js";
import type { LineSide } from "./files/shown-file.js";
import { safeInvoke } from "./invoke.js";

// Extension-only markdown detection (grill §5). Case-insensitive; `.mdx` is
// deliberately excluded — it's JSX-in-markdown, which comrak won't render as
// plain GFM.
const MARKDOWN_EXTENSIONS = new Set(["md", "markdown", "mdown", "mkd"]);

export function isMarkdownPath(path: string): boolean {
	const dot = path.lastIndexOf(".");
	if (dot === -1) return false;
	return MARKDOWN_EXTENSIONS.has(path.slice(dot + 1).toLowerCase());
}

/** The source lines a rendered block shows, on the side of the diff that
 *  holds them. */
export interface BlockSource {
	readonly side: LineSide;
	readonly first: number;
	readonly last: number;
}

/** Which two versions of a markdown file to compare, and how. */
export interface MarkdownDiffRequest {
	readonly repoPath: string;
	readonly path: string;
	/** What a renamed file was called, which its before side is read by. */
	readonly oldPath: string | null;
	readonly before: RevSpec;
	readonly after: RevSpec;
	readonly ignoreWhitespace: boolean;
	readonly contextLines: number;
}

/** Diffs a markdown file as rendered blocks, which every layout is drawn from.
 *  Each image in them carries the repository as this window names it, because
 *  the window asks for the image by that name. */
export function renderMarkdownDiff({
	repoPath,
	path,
	oldPath,
	before,
	after,
	ignoreWhitespace,
	contextLines,
}: MarkdownDiffRequest): Promise<MarkdownDiff> {
	return safeInvoke("render_markdown_diff", {
		path: repoPath,
		assetRepo: repoPath,
		filePath: path,
		oldPath,
		beforeRev: before,
		afterRev: after,
		ignoreWhitespace,
		contextLines,
	});
}
