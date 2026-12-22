import type { RefLabel, RefType, ThreadState } from "./command-replies.js";

// Navigation context for the currently-selected commit, derived from the
// loaded graph list. Emitted by CommitGraph, consumed by CommitDetail.
export interface CommitNav {
	index: number; // 1-based position among real commits (WIP row excluded)
	total: number; // count of loaded real commits
	hasMore: boolean; // true if older commits exist but aren't loaded yet
	newerOid: string | null; // adjacent commit toward HEAD (up); null at top
	olderOid: string | null; // adjacent commit toward root (down); null at loaded tail
	childOids: string[]; // loaded commits whose parent_oids include this commit
}

/** The linked worktree the user agreed to remove so its branch can be deleted. */
export interface WorktreeRemoval {
	name: string;
	path: string;
	go_ahead: boolean;
}

/**
 * A hunk as the view showed it, which a hunk or line action names. The backend
 * looks for it in the file's diff as it is now and refuses with `stale_hunk`
 * when the file no longer has it.
 */
export interface ShownHunk {
	readonly old_start: number;
	readonly fingerprint: string;
}

export interface DiffRequestOptions {
	contextLines: number;
	ignoreWhitespace: boolean;
	showFullFile: boolean;
}

export type ContentMode = "hunk" | "full";
export type LayoutMode = "inline" | "split";
export type RenderMode = "source" | "rendered";

// Graph display settings — user-configurable layout constants for the commit graph.
// Defaults live in graph-constants.ts. A future settings page will persist and
// expose these values; the pure functions that produce SVG paths accept them as
// a parameter so they re-derive correctly when settings change.
export interface GraphDisplaySettings {
	rowHeight: number; // px per commit row
	laneWidth: number; // px per swimlane column
	dotRadius: number; // px radius of commit dots
	edgeStroke: number; // px stroke width for rails / connections
	mergeStroke: number; // px stroke width for merge-commit circles
	pillStroke: number; // px stroke width for ref-pill connector lines
}

// Per-status breakdown shown on the synthetic WIP row in the graph.
export interface WipStats {
	modified: number;
	new: number;
	deleted: number;
	renamed: number;
	typechange: number;
	conflicted: number;
}

// Overlay types — global grid coordinate system for SVG overlay
export interface OverlayNode {
	oid: string;
	x: number; // swimlane index (column)
	y: number; // row index
	colorIndex: number;
	isMerge: boolean;
	isBranchTip: boolean;
	isStash: boolean;
	isWip: boolean;
}

export interface OverlayConnection {
	childX: number; // child column
	childY: number; // child row
	parentX: number; // parent column
	parentY: number; // parent row
	colorIndex: number;
	dashed: boolean;
}

export interface OverlayGraphData {
	nodes: OverlayNode[];
	connections: OverlayConnection[];
	maxColumns: number;
}

export interface OverlayPath {
	d: string;
	colorIndex: number;
	dashed: boolean;
	minRow: number;
	maxRow: number;
}

export interface OverlayRefPill {
	x: number; // left edge of pill in SVG space
	y: number; // vertical center (cy(rowIndex))
	width: number; // computed from text measurement + padding
	textWidth: number; // raw canvas-measured text width (for precise foreignObject sizing)
	height: number; // PILL_HEIGHT constant
	name: string; // fully-qualified ref (refs/heads/x, refs/remotes/origin/x)
	label: string; // original ref short_name
	truncatedLabel: string; // possibly truncated with "…"
	refType: RefType; // for icon rendering
	colorIndex: number; // for laneColor() fill
	isHead: boolean; // full brightness, bold text
	isRemoteOnly: boolean; // 65-70% opacity dimming
	isNonHead: boolean; // brightness(0.75)
	overflowCount: number; // 0 = no badge, >0 = "+N" badge
	/** The hovered row's lane name: a real pill, drawn dimmed. */
	isGhost?: boolean;
	allRefs: RefLabel[]; // all refs on this commit (for hover expansion)
	dotCx: number; // target commit dot X coordinate
	dotCy: number; // target commit dot Y coordinate
	commitColorIndex: number; // commit's lane color for connector line
	rowIndex: number; // for virtualization filtering
	isHollow: boolean; // true for merge/stash/WIP dots, drawn as an outline
}

export type RebasePreviewTarget =
	| { kind: "commit"; oid: string }
	| { kind: "branch"; refName: string };

// What an interactive rebase replays its commits onto: the branch that points
// at the base commit, the commit itself when no branch does, or the root.
export type RebaseBase =
	| { kind: "branch"; name: string }
	| { kind: "commit"; oid: string }
	| { kind: "root" };

/** Whether a comment reaches the agent on submit or waits in the review's batch. */
export type Delivery = "send" | "hold";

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
