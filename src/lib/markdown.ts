import type { MarkdownDiff } from "./command-replies.js";
import { safeInvoke } from "./invoke.js";
import type { RevSpec } from "./rev-spec.js";
import type { LineSide } from "./shown-file.js";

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

// The file a rendered diff is of: its current path and, for a rename, the old
// path its before side is read by. Named so the two paths cannot be swapped at
// a call site.
export interface MarkdownDiffFile {
	path: string;
	oldPath: string | null;
}

// Diff a markdown file between two revs. The frontend projects every layout
// (inline/split × full/hunk) from the returned diff's rows without re-invoking
// Rust. `assetRepo` is the repository as this window names it: each image in
// the rows carries it, because the window asks for the image by that name.
export function renderMarkdownDiff(
	repoPath: string,
	file: MarkdownDiffFile,
	beforeRev: RevSpec,
	afterRev: RevSpec,
	ignoreWhitespace: boolean,
	contextLines: number,
): Promise<MarkdownDiff> {
	return safeInvoke("render_markdown_diff", {
		path: repoPath,
		assetRepo: repoPath,
		filePath: file.path,
		oldPath: file.oldPath,
		beforeRev,
		afterRev,
		ignoreWhitespace,
		contextLines,
	});
}
