// TypeScript DTO interfaces mirroring the Rust DTOs in src-tauri/src/types.rs, the commit
// graph's in src-tauri/git/src/types.rs, and the review schema's in src-tauri/review/src/types.rs
// Use string literal unions (not enum) — matches serde default serialization

import type { Markup } from "./markup.js";

export type EdgeType =
	| "Straight"
	| "MergeLeft"
	| "MergeRight"
	| "ForkLeft"
	| "ForkRight";
export type RefType = "LocalBranch" | "RemoteBranch" | "Tag" | "Stash";
export type FileStatusType =
	| "New"
	| "Modified"
	| "Deleted"
	| "Renamed"
	| "Typechange"
	| "Conflicted";
/** "NoNewline" is git's "\ No newline at end of file" marker. It annotates the
 *  line above it rather than being a line of either side, so it carries no line
 *  numbers, occupies no row in the split view, and cannot be selected. It keeps
 *  its index in the hunk's line array, which is what staging addresses lines by. */
export type DiffOrigin = "Context" | "Add" | "Delete" | "NoNewline";

// start/end are UTF-16 code-unit indices — `content.slice(start, end)` is the
// intended read; Rust converts from its byte offsets before serializing.
export interface MergedSpan {
	start: number;
	end: number;
	syntax_class: string;
	emphasized: boolean;
}

export interface GraphEdge {
	from_column: number;
	to_column: number;
	edge_type: EdgeType;
	color_index: number;
	dashed: boolean;
}

export interface RefLabel {
	name: string;
	short_name: string;
	ref_type: RefType;
	is_head: boolean;
	color_index: number;
}

export interface GraphCommit {
	oid: string;
	short_oid: string;
	summary: string;
	body: string | null;
	author_name: string;
	author_email: string;
	author_timestamp: number;
	parent_oids: string[];
	column: number;
	color_index: number;
	edges: GraphEdge[];
	refs: RefLabel[];
	is_head: boolean;
	is_merge: boolean;
	is_branch_tip: boolean;
	is_stash: boolean;
	in_head_chain: boolean;
	/** The ref on the commit that opened this row's lane, or null when nothing points at it.
	 *  Names the line of history the row belongs to, which the nearest ref above it does not:
	 *  a column reused by a later branch, and a tag inside someone else's lane, are both
	 *  nearer without naming anything. Computed over the whole walk, so it holds for a row
	 *  whose lane tip has not been paged in. */
	lane_ref: RefLabel | null;
}

export interface GraphResponse {
	commits: GraphCommit[];
	max_columns: number;
	revision: number;
	/** False when the graph may predate a change the watcher reported. */
	checked: boolean;
}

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

export type MatchType = "Sha" | "Message" | "Ref" | "Author";

export interface SearchResult {
	oid: string;
	match_types: MatchType[];
}

export interface BranchInfo {
	name: string;
	is_head: boolean;
	upstream: string | null;
	ahead: number;
	behind: number;
	last_commit_timestamp: number;
	/** The remote of a remote-tracking branch, which may itself hold a "/". Null for a
	 *  local branch, and for a remote branch whose remote the backend could not name. */
	remote: string | null;
}

/** Why removing a linked worktree may lose work. */
export type RemovalRisk =
	| { kind: "changes" }
	| { kind: "unchecked" }
	| { kind: "locked"; reason: string | null }
	| { kind: "submodules" };

/** What deleting a local branch would have to do about the worktree holding it. */
export type BranchHold =
	| { kind: "not_held" }
	| { kind: "offer"; name: string; path: string }
	| { kind: "warn"; name: string; path: string; reasons: RemovalRisk[] }
	| {
			kind: "refuse";
			paths: string[];
			reason:
				| "mismatched"
				| "several_holders"
				| "open_in_tab"
				| "checked_out"
				| "rebasing"
				| "bisecting"
				| "missing";
	  };

/** The linked worktree the user agreed to remove so its branch can be deleted. */
export interface WorktreeRemoval {
	name: string;
	path: string;
	go_ahead: boolean;
}

/** A local branch as its delete found it. Undo names the delete by `deletion`, and
 *  the backend puts the branch back with the settings it kept under that number.
 *  `head_oid` is where HEAD was when it went, or null while HEAD had no commit. */
export interface DeletedBranch {
	deletion: number;
	name: string;
	tip: string;
	head_oid: string | null;
}

export interface StashEntry {
	index: number;
	name: string;
	short_name: string;
	oid: string;
	parent_oid: string | null;
}

export interface RefsResponse {
	local: BranchInfo[];
	remote: BranchInfo[];
	tags: RefLabel[];
	stashes: StashEntry[];
}

export interface FileStatus {
	path: string;
	/** Exact bytes when the displayed path needs byte escapes. */
	path_bytes?: number[];
	old_path_bytes?: number[];
	/** Where a renamed file came from. Null for every other status. */
	old_path: string | null;
	status: FileStatusType;
	is_binary: boolean;
	can_take_sides?: boolean;
}

/** One row of the file finder's source list, from `list_tracked_files`. */
export interface TrackedFile {
	path: string;
	/** Whether a staged or unstaged change touches this file. */
	changed: boolean;
}

export interface WorkingTreeStatus {
	unstaged: FileStatus[];
	staged: FileStatus[];
	conflicted: FileStatus[];
}

export type OperationType =
	| "None"
	| "Merge"
	| "Rebase"
	| "CherryPick"
	| "Revert";

// Where a bare `git push` would send the current branch, resolved in Rust through
// pushRemote/pushDefault (mirrors the Rust PushTarget). Either field is null when
// git cannot name one — a detached HEAD, or no resolvable remote.
export interface PushTarget {
	remote: string | null;
	branch: string | null;
}

/** How continuing a cherry-pick or revert ended: committed, ended without a commit
 *  because the resolution left nothing to commit, or waiting for a message. */
export type Conclusion = "committed" | "skipped" | "needs_message";

export interface OperationInfo {
	op_type: OperationType;
	source_branch: string | null;
	target_branch: string | null;
	/** The full oid a rebase replays onto, whether or not a branch names it. */
	onto_oid: string | null;
	progress: string | null;
	rebase_message: string | null;
	/** The commit a cherry-pick applies or a revert undoes. Null for a merge or a rebase. */
	commit: OperationCommit | null;
}

export interface OperationCommit {
	oid: string;
	summary: string;
}

/**
 * One stretch of a conflicted file as git wrote it. A merged stretch is text git
 * settled, shown in each pane as that side's own lines. A conflict holds the
 * lines each side brought between git's markers.
 */
export type MergeRegion =
	| {
			readonly type: "merged";
			readonly oursLines: readonly string[];
			readonly theirsLines: readonly string[];
			readonly mergedLines: readonly string[];
	  }
	| {
			readonly type: "conflict";
			readonly oursLines: readonly string[];
			readonly theirsLines: readonly string[];
	  };

export interface MergeSides {
	/** In a refined conflict, the Incoming index partnered with each Current line. */
	readonly conflict_partners?: Readonly<
		Record<number, readonly (number | null)[]>
	>;
	readonly revision: string;
	readonly base_oid: string | null;
	readonly current_label: string | null;
	readonly incoming_label: string | null;
	readonly regions: readonly MergeRegion[];
	/** Each side numbers its source lines from one. Undecorated lines are absent. */
	readonly ours_spans?: Readonly<Record<number, readonly MergedSpan[]>>;
	readonly theirs_spans?: Readonly<Record<number, readonly MergedSpan[]>>;
}

/**
 * How the split view should seat a changed line, decided by the backend's
 * run-level word diff. `partner` names the hunk-line index of the homologous
 * opposite-side line; `alone` has no counterpart; `unknown` (or an absent
 * field, in fixtures) means no word diff ran. The verdict is per run: a
 * block whose lines are all unknown pairs positionally, as before the word
 * diff existed.
 */
export type LinePairing =
	| { kind: "partner"; line: number }
	| { kind: "alone" }
	| { kind: "unknown" };

export interface DiffLine {
	origin: DiffOrigin;
	content: string;
	old_lineno: number | null;
	new_lineno: number | null;
	spans: MergedSpan[];
	pairing?: LinePairing;
}

export interface DiffHunk {
	header: string;
	old_start: number;
	old_lines: number;
	new_start: number;
	new_lines: number;
	/** Only staged and unstaged hunks accept line actions. */
	readonly fingerprint?: string;
	lines: DiffLine[];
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

export type DiffStatus =
	| "Added"
	| "Deleted"
	| "Modified"
	| "Renamed"
	| "Copied"
	| "Untracked"
	| "Unknown";

export interface FileDiff {
	path: string;
	/** Exact bytes when the displayed path needs byte escapes. */
	path_bytes?: number[];
	old_path_bytes?: number[];
	/** Where a renamed file came from. Null for every other status. */
	old_path: string | null;
	status: DiffStatus;
	is_binary: boolean;
	/** The size in bytes on each side. Null where the file does not exist on
	 *  that side, and on both in a commit's file list, which reads no content. */
	old_size: number | null;
	new_size: number | null;
	/** The git blob id of the content on each side. Null where the size is, and
	 *  on a working-tree side git has not hashed. */
	old_id: string | null;
	new_id: string | null;
	hunks: DiffHunk[];
}

/** What a hunk or line action leaves of the file on the side it acted on. */
export interface LineActionOutcome {
	file_still_changed: boolean;
}

export interface DiffRequestOptions {
	contextLines: number;
	ignoreWhitespace: boolean;
	showFullFile: boolean;
}

export type ContentMode = "hunk" | "full";
export type LayoutMode = "inline" | "split";
export type RenderMode = "source" | "rendered";

// How the rendered markdown diff presents a changed block: two copies
// (before red, after green) or one merged suggestion-mode copy with del/ins
// marks, the way docs tools show tracked changes.
export type RenderedDiffStyle = "copies" | "merged";

export interface HeadCommitMessage {
	oid: string;
	subject: string;
	body: string | null;
}

export interface CommitDetail {
	oid: string;
	short_oid: string;
	summary: string;
	body: string | null;
	message: string;
	author_name: string;
	author_email: string;
	author_timestamp: number;
	committer_name: string;
	committer_email: string;
	committer_timestamp: number;
	parent_oids: string[];
}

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

// Diff size for one commit (or the WIP row) — feeds the graph's Diff column
// bar + number. Mirrors the Rust DiffStat DTO (snake_case).
export interface DiffStat {
	insertions: number;
	deletions: number;
	files_changed: number;
}

// Overlay types — global grid coordinate system for SVG overlay (Phase 20+)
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

// Interactive rebase types (mirrors src-tauri/src/types.rs RebaseTodoItem)
export interface RebaseTodoItem {
	oid: string;
	short_oid: string;
	summary: string;
	author_name: string;
	author_timestamp: number;
}

// Mirrors src-tauri/src/commands/interactive_rebase.rs RebaseTodo. A null
// base_oid means the listing starts at the repository root, which rebases
// from --root.
export interface RebaseTodo {
	source: {
		ref_name: string;
		tip_oid: string;
	};
	base_oid: string | null;
	base_branch: string | null;
	items: RebaseTodoItem[];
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

// Review session schema (mirrors src-tauri/review/src/types.rs Phase 65 keystone)
// String-for-string with the Rust on-wire shape: PascalCase enum strings,
// snake_case fields, nullable optionals for Rust Option<T>.
export type Source = "Diff" | "FullFile";
export type Side = "Old" | "New";

export interface Anchor {
	commit_oid: string;
	file_path: string;
	source: Source;
	side: Side;
	start_line: number;
	end_line: number;
}

// Where a current-file comment is pinned: the block of the working-tree file the
// user selected, and which occurrence of it they picked. Mirrors the Rust
// ContentPin. The ordinal decides which occurrence to render against and never
// whether the thread is stale.
export interface ContentPin {
	file_path: string;
	block: string;
	ordinal: number;
	start_line: number;
	end_line: number;
}

// One anchored root comment plus its flat replies. Mirrors the Rust
// RenderedThread: the stored row plus its markdown body rendered to sanitized
// HTML at list time.
export interface Thread {
	id: string;
	review_id: string;
	text: string;
	anchor: Anchor | null;
	cached_excerpt: string | null;
	commit_oid?: string | null;
	// A current-file thread's target: the file's own content rather than a
	// commit. Exclusive with `anchor`, and the only shape carrying no oid.
	content_pin?: ContentPin | null;
	// Where the backend last found the pinned block, so the card renders at the
	// line the block moved to. The frontend never searches the file itself.
	resolved_start_line?: number | null;
	state: ThreadState;
	stale: boolean;
	channel: Channel;
	// Held in the review's batch: the agent cannot read it until the batch is sent.
	pending: boolean;
	// About the whole file rather than the lines its anchor or pin spans, which
	// then span the file. Such a thread carries no excerpt.
	whole_file: boolean;
	// Whether the thread's review holds a batch, which a new reply joins.
	batch_held: boolean;
	// The states a UI gesture may legally move this thread to, in presentation
	// order — precomputed by the backend from the one transition matrix
	// (ThreadState::allowed_transitions, human channel). ThreadCard renders
	// these verbatim instead of re-deriving the matrix locally.
	allowed_transitions: readonly ThreadState[];
	// Present only on threads returned by `list_threads` (the render batch);
	// optional so optimistic/raw shapes elsewhere still type-check. ThreadCard
	// `{@html}`s it, falling back to escaped raw `text` when absent.
	text_html?: Markup;
	// Syntax spans for each line of `cached_excerpt`, over the code past a diff
	// line's gutter, in UTF-16 offsets. Present only from `list_threads`, like
	// `text_html`; the excerpt renders uncoloured without it.
	excerpt_spans?: readonly (readonly MergedSpan[])[];
	replies: readonly Reply[];
	// Every state change the thread went through, oldest first. Present only
	// from `list_threads`; the card shows no events without it.
	history?: readonly StateChange[];
	// Each move onto the rewritten copy of the thread's commit, oldest first.
	// Present only from `list_threads`, like `history`.
	follows?: readonly ThreadFollow[];
	// Wall-clock seconds when the root comment was submitted.
	created_at: number;
}

// A flat reply under a thread. Mirrors the Rust RenderedReply — no anchor, no
// state: state lives on the thread, never on a reply.
export interface Reply {
	readonly id: string;
	readonly text: string;
	readonly text_html: Markup;
	readonly channel: Channel;
	readonly created_at: number;
	/** Held in the review's batch: the agent cannot read it until the batch is sent. */
	readonly pending: boolean;
	/** The review panel has shown it to the user. A human reply is seen as it is written. */
	readonly seen: boolean;
}

/** Whether a comment reaches the agent on submit or waits in the review's batch. */
export type Delivery = "send" | "hold";

// One move of a thread's state: to which state, by which channel, when, and
// the commit the agent named as its fix. Mirrors the Rust StateChange.
export interface StateChange {
	readonly state: ThreadState;
	readonly channel: Channel;
	readonly commit: string | null;
	readonly created_at: number;
}

// One move of a thread onto the rewritten copy of its commit: the commit it
// left, the copy, and when. Mirrors the Rust Followed.
export interface ThreadFollow {
	readonly from: string;
	readonly to: string;
	readonly created_at: number;
}

// The per-repo draft row: the composer's autosave target, with no review
// foreign key so a cancelled composer strands nothing.
export interface Draft {
	text: string;
	anchor: Anchor | null;
	whole_file: boolean;
}

// The closed sets the store's CHECK constraints enforce. Milestone 2 owns the
// transitions between them; milestone 1 writes only `open` / `human`.
export type ThreadState = "open" | "addressed" | "done" | "dismissed";
export type Channel = "human" | "agent";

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

// A durable, per-repo collection of threads plus a state derived from its sent
// threads: open while one still waits on someone, stale once every such thread
// points at code that is gone, settled when none waits.
export type ReviewState = "open" | "stale" | "settled";

export interface Review {
	id: string;
	title: string;
	state: ReviewState;
	/** Whether the agent may read it: sent a thread and not archived. */
	visible_to_agent: boolean;
	/** Put away by the user: listed apart and unseen by the agent. */
	archived: boolean;
	thread_count: number;
	/** Threads still waiting on someone: open or addressed. */
	unresolved_count: number;
	/** Held threads and replies, which reach the agent when the batch is sent. */
	pending_count: number;
	created_at: number;
}

// Why a comment cannot be jumped to / no longer resolves against the repo.
// Mirrors the Rust OrphanReason enum (PascalCase variant strings, no rename_all,
// following the Source/Side convention above).
export type OrphanReason =
	| "CommitGone"
	| "FileGone"
	| "LineOutOfRange"
	| "ContentGone";

// Per-comment resolvability classification (mirrors the Rust CommentResolution
// struct, snake_case-irrelevant single-word fields; reason is null when resolvable).
export interface CommentResolution {
	id: string;
	resolvable: boolean;
	reason: OrphanReason | null;
}

// Current snapshot OIDs for the repo (mirrors the Rust RepoSnapshots struct;
// Serialize snake_case, nullable for Rust Option<String>). Per repo, not per
// review — D8 makes the pins repo-level.
export interface ReviewSnapshots {
	working_tree_snapshot: string | null;
	index_snapshot: string | null;
}

// A commit hand-picked into the active review session (mirrors the Rust
// SessionCommit struct from Plan 66-01, Serialize-default snake_case fields).
export interface SessionCommit {
	oid: string;
	short_oid: string;
	summary: string;
	// True for an auto-created review snapshot (working-tree/index), not a
	// hand-picked commit. The panel hides EMPTY snapshot sections (260531-l02d).
	is_snapshot: boolean;
	/** The ref naming the line of history the graph drew this commit on; null off the graph. */
	lane_ref: RefLabel | null;
	/** The graph's lane colour for this commit; null off the graph. */
	color_index: number | null;
	author_timestamp: number | null;
	/** False when the repository no longer has the commit at all. */
	exists: boolean;
	/** False for a commit in the review only because a thread was left on it. */
	picked: boolean;
}
