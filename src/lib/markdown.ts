import type { LineSide } from "./blame-target.js";
import { safeInvoke } from "./invoke.js";
import type { Markup } from "./markup.js";
import type { RevSpec } from "./rev-spec.js";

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

// One row of a block-level markdown diff, in document reading order. Mirrors the
// Rust `DiffRow` union (serde `kind` tag, camelCase fields). `changed` always
// carries its before/after fragments (the split columns) and, when one can be
// built, a `mergedHtml`: ONE copy carrying `md-word-*` del/ins marks, which is
// what the inline view renders.
//
// Every row carries its 1-based inclusive source-line span on the AFTER axis so
// hunk context is budgeted by line distance, matching Source. `removed` has no
// after side: it carries its before span plus `afterAnchor` — the after-side
// line the deletion sits at — keeping all context math on one axis.
export type DiffRow =
	| {
			kind: "unchanged";
			html: Markup;
			blockKind: string;
			afterStart: number;
			afterEnd: number;
	  }
	| { kind: "added"; html: Markup; afterStart: number; afterEnd: number }
	| {
			kind: "removed";
			html: Markup;
			beforeStart: number;
			beforeEnd: number;
			afterAnchor: number;
	  }
	| {
			kind: "changed";
			beforeHtml: Markup;
			afterHtml: Markup;
			beforeSpan: readonly [start: number, end: number];
			// The suggestion-mode fragment: ONE copy carrying del/ins marks and
			// red/green leaves together; absent when no merged copy could be
			// built and the merged view falls back to the before/after pair.
			mergedHtml?: Markup;
			// Whether the fragments already point at what changed. True lets the
			// renderer drop the block-level wash so the tinted leaf carries the
			// highlight alone; absent (false) means the row has nothing to point
			// at and must keep the wash, or it renders as two identical copies.
			hasTints?: boolean;
			// The hunk-mode copy of a changed CONTAINER (list, table): the merged
			// copy with unchanged leaves outside the context window dropped, so a
			// twenty-item list whose one item changed does not render whole.
			// Absent for single-leaf blocks and whenever nothing was folded — the
			// merged copy then serves both modes.
			// The two sides render to the same visible text. A rewrap changes the
			// source lines but not one rendered word, so the row has nothing to
			// tint and would draw as an untinted block the reader cannot tell
			// from an unchanged one. The view says so instead.
			rendersIdentically?: boolean;
			hunkMergedHtml?: Markup;
			// The same fold applied to the two split-column fragments, each with
			// a `rendered-fold-note` marker element spliced in at every gap a
			// fold left. Absent under the same conditions as `hunkMergedHtml`.
			hunkBeforeHtml?: Markup;
			hunkAfterHtml?: Markup;
			afterStart: number;
			afterEnd: number;
	  };

export type SourceLineRewrite =
	| { kind: "frontMatter"; sourceLines: number; renderedLines: number }
	| { kind: "unsupported" };

// Mirrors the Rust MarkdownDiff struct. whitespaceOnly marks source edits
// between blocks that have no visible change in Rendered.
export type MarkdownDiff = {
	rows: DiffRow[];
	whitespaceOnly: boolean;
	// The after-axis source lines the backend's line diff marked changed,
	// sorted. The hunk-mode row fold measures context distance to these lines
	// directly, rather than to a changed row's whole span.
	changedLines: number[];
	beforeLineRewrite?: SourceLineRewrite;
	afterLineRewrite?: SourceLineRewrite;
};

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
	return safeInvoke<MarkdownDiff>("render_markdown_diff", {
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
