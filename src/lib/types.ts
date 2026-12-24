import type { RefLabel, RefType, ThreadState } from "./command-replies.js";

// Navigation context for the currently-selected commit, derived from the
// loaded graph list. Emitted by CommitGraph, consumed by CommitDetail.
export interface CommitNav {
	readonly index: number; // 1-based position among real commits (WIP row excluded)
	readonly total: number; // count of loaded real commits
	readonly hasMore: boolean; // true if older commits exist but aren't loaded yet
	readonly newerOid: string | null; // adjacent commit toward HEAD (up); null at top
	readonly olderOid: string | null; // adjacent commit toward root (down); null at loaded tail
	readonly childOids: readonly string[]; // loaded commits whose parent_oids include this commit
}

export type ContentMode = "hunk" | "full";
export type LayoutMode = "inline" | "split";
export type RenderMode = "source" | "rendered";

// Graph display settings — user-configurable layout constants for the commit graph.
// Defaults live in graph-constants.ts. A future settings page will persist and
// expose these values; the pure functions that produce SVG paths accept them as
// a parameter so they re-derive correctly when settings change.
export interface GraphDisplaySettings {
	readonly rowHeight: number; // px per commit row
	readonly laneWidth: number; // px per swimlane column
	readonly dotRadius: number; // px radius of commit dots
	readonly edgeStroke: number; // px stroke width for rails / connections
	readonly mergeStroke: number; // px stroke width for merge-commit circles
	readonly pillStroke: number; // px stroke width for ref-pill connector lines
}

// Per-status breakdown shown on the synthetic WIP row in the graph.
export interface WipStats {
	readonly modified: number;
	readonly new: number;
	readonly deleted: number;
	readonly renamed: number;
	readonly typechange: number;
	readonly conflicted: number;
}

// Overlay types — global grid coordinate system for SVG overlay
export interface OverlayNode {
	readonly oid: string;
	readonly x: number; // swimlane index (column)
	readonly y: number; // row index
	readonly colorIndex: number;
	readonly isMerge: boolean;
	readonly isBranchTip: boolean;
	readonly isStash: boolean;
	readonly isWip: boolean;
}

export interface OverlayConnection {
	readonly childX: number; // child column
	readonly childY: number; // child row
	readonly parentX: number; // parent column
	readonly parentY: number; // parent row
	readonly colorIndex: number;
	readonly dashed: boolean;
}

export interface OverlayGraphData {
	readonly nodes: readonly OverlayNode[];
	readonly connections: readonly OverlayConnection[];
	readonly maxColumns: number;
}

export interface OverlayPath {
	readonly d: string;
	readonly colorIndex: number;
	readonly dashed: boolean;
	readonly minRow: number;
	readonly maxRow: number;
}

export interface OverlayRefPill {
	readonly x: number; // left edge of pill in SVG space
	readonly y: number; // vertical center (cy(rowIndex))
	readonly width: number; // computed from text measurement + padding
	readonly textWidth: number; // raw canvas-measured text width (for precise foreignObject sizing)
	readonly height: number; // PILL_HEIGHT constant
	readonly name: string; // fully-qualified ref (refs/heads/x, refs/remotes/origin/x)
	readonly label: string; // original ref short_name
	readonly truncatedLabel: string; // possibly truncated with "…"
	readonly refType: RefType; // for icon rendering
	readonly colorIndex: number; // for laneColor() fill
	readonly isHead: boolean; // full brightness, bold text
	readonly isRemoteOnly: boolean; // 65-70% opacity dimming
	readonly overflowCount: number; // 0 = no badge, >0 = "+N" badge
	/** The hovered row's lane name: a real pill, drawn dimmed. */
	readonly isGhost?: boolean;
	readonly allRefs: readonly RefLabel[]; // all refs on this commit (for hover expansion)
	readonly dotCx: number; // target commit dot X coordinate
	readonly dotCy: number; // target commit dot Y coordinate
	readonly commitColorIndex: number; // commit's lane color for connector line
	readonly rowIndex: number; // for virtualization filtering
	readonly isHollow: boolean; // a merge's dot, drawn as an outline
}

// What an interactive rebase replays its commits onto: the branch that points
// at the base commit, the commit itself when no branch does, or the root.
export type RebaseBase =
	| { readonly kind: "branch"; readonly name: string }
	| { readonly kind: "commit"; readonly oid: string }
	| { readonly kind: "root" };

/** Which review threads show: those in one of `states`, and a stale one only
 * while `stale` is on. */
export interface ThreadFilter {
	readonly states: readonly ThreadState[];
	readonly stale: boolean;
}

/** Presentation filter for the active review. "none" hides review content
 * while keeping the review store and management actions alive. */
export type ReviewFilter = ThreadFilter | "none";

/** Semantic color bucket for review count pills. */
export type ReviewTone = "open" | "addressed" | "done" | "dismissed" | "stale";

/** How many counted threads fall in each tone, for a badge that splits by state. */
export type ReviewTally = Partial<Record<ReviewTone, number>>;
