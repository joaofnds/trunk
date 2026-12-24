// Written by `just command-types` from the parameters the Rust commands declare. Change
// the Rust command and run it again.

import type { Anchor, BranchName, CommitId, ConfirmedFile, LineSpan, RebaseSource, RemoteName, ReplyId, ReviewId, ThreadId, ThreadState, UpdatePermit } from "./command-replies.js";

/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;

export type Delivery = "send" | "hold";

export type Detection = { 
/**
 * Changes that only changed whitespace (`-w`).
 */
ignoreWhitespace: boolean, 
/**
 * Lines moved or copied within the file (`-M`).
 */
moves: boolean, 
/**
 * Lines moved or copied from other files the same commit changed (`-C`).
 */
copies: boolean, };

export type DiffRequestOptions = { contextLines: number, ignoreWhitespace: boolean, showFullFile: boolean, };

export type GitPath = string | ReadonlyArray<number>;

export type IgnoreLists = "applied" | "leftOut";

export type MergeBaseSelection = { ordinal: number, ours: ReadonlyArray<string>, theirs: ReadonlyArray<string>, };

export type MergeReadPurpose = "editor" | "resolution";

export type NewMessage = { subject: string, body: string | null, };

export type PullStrategy = "ff" | "ff-only" | "rebase";

export type RebaseAction = "pick" | "reword" | "squash" | "drop";

export type RebasePreviewTarget = { "kind": "commit", oid: CommitId, } | { "kind": "branch", refName: string, };

export type RebaseTodoAction = { oid: CommitId, action: RebaseAction, newMessage: string | null, };

export type RefVisibility = { 
/**
 * Full ref names, as `RefLabel::name` carries them.
 */
hiddenRefs: ReadonlyArray<string>, 
/**
 * Stash commit OIDs in hex. A stash has no stable name, so it is keyed by its commit.
 */
hiddenStashes: ReadonlyArray<string>, };

export type ResetMode = "soft" | "mixed" | "hard";

export type RevSpec = { "type": "workingTree" } | { "type": "index" } | { "type": "head" } | { "type": "empty" } | { "type": "commit", oid: CommitId, };

export type ShownHunk = { old_start: number, fingerprint: string, };

export type SnapshotKind = "workdir" | "index";

export type TagName = string & { readonly [kind]: "TagName" };

export type WorktreeRemoval = { name: string, path: string, go_ahead: boolean, };

export interface CommandArguments {
	add_commit_thread: { path: string; commitOid: CommitId; text: string; delivery: Delivery };
	add_current_file_thread: { path: string; filePath: string; startLine: number; endLine: number; text: string; delivery: Delivery; wholeFile: boolean };
	add_reply: { path: string; threadId: ThreadId; text: string; delivery: Delivery };
	add_review_commit: { path: string; oid: CommitId };
	add_thread: { path: string; text: string; anchor: Anchor; cachedExcerpt: string; delivery: Delivery; wholeFile: boolean };
	amend_commit: { path: string; message?: NewMessage | null; expectedHeadOid: CommitId };
	archive_review: { path: string; reviewId: ReviewId };
	branch_hold: { path: string; branchName: BranchName };
	cancel_remote_op: { path: string };
	canonical_repo_path: { path: string };
	check_undo_available: { path: string };
	checkout_branch: { path: string; branchName: BranchName };
	checkout_commit: { path: string; oid: CommitId };
	checkout_remote_branch: { path: string; remoteRef: string };
	cherry_pick: { path: string; oid: CommitId };
	cherry_pick_abort: { path: string };
	cherry_pick_continue: { path: string; message?: string | null };
	close_repo: { path: string };
	commit_stat: { path: string; oid: CommitId };
	commits_only_on_branch: { path: string; branchName: BranchName };
	compare_stat: { path: string; baseOid?: CommitId | null; targetOid: CommitId };
	create_branch: { path: string; name: string; fromOid?: CommitId | null };
	create_commit: { path: string; subject: string; body?: string | null };
	create_review: { path: string; title?: string | null };
	create_tag: { path: string; oid: CommitId; tagName: string; message: string };
	delete_branch: { path: string; branchName: BranchName; worktree?: WorktreeRemoval | null };
	delete_draft: { path: string };
	delete_remote_branch: { path: string; branchName: string };
	delete_remote_tag: { path: string; remote: RemoteName; tagName: TagName };
	delete_reply: { path: string; id: ReplyId };
	delete_review: { path: string; reviewId: ReviewId };
	delete_tag: { path: string; tagName: TagName };
	delete_thread: { path: string; id: ThreadId };
	diff_commit_file: { path: string; oid: CommitId; filePath: GitPath; options: DiffRequestOptions };
	diff_compare_file: { path: string; baseOid?: CommitId | null; targetOid: CommitId; filePath: GitPath; options: DiffRequestOptions };
	diff_staged: { path: string; filePath: string; options: DiffRequestOptions };
	diff_unstaged: { path: string; filePath: string; options: DiffRequestOptions };
	discard_all: { path: string; filePaths: ReadonlyArray<GitPath> };
	discard_file: { path: string; filePath: GitPath };
	discard_files: { path: string; filePaths: ReadonlyArray<GitPath> };
	discard_hunk: { path: string; filePath: string; hunk: ShownHunk; options?: DiffRequestOptions | null };
	discard_lines: { path: string; filePath: string; hunk: ShownHunk; lineIndices: ReadonlyArray<number>; options?: DiffRequestOptions | null };
	edit_reply: { path: string; id: ReplyId; text: string };
	edit_thread: { path: string; id: ThreadId; text: string };
	enclosing_repository: { path: string };
	ensure_review_snapshot: { path: string; kind: SnapshotKind };
	fast_forward_to: { path: string; targetOid: CommitId };
	file_history: { path: string; commit: CommitId; filePath: GitPath; skip: number };
	file_history_starts: { path: string; side: RevSpec; filePath: GitPath };
	file_version: { path: string; oid: CommitId; filePath: GitPath; options: DiffRequestOptions };
	force_close_repo: { path: string };
	generate_review_doc: { path: string; reviewId: ReviewId; threadIds: ReadonlyArray<ThreadId> };
	get_commit_detail: { path: string; oid: CommitId };
	get_commit_graph: { path: string; offset: number; loaded?: number | null; through?: CommitId | null; revision?: number | null };
	get_commit_stats: { path: string; offset: number; count?: number | null; revision?: number | null };
	get_dirty_counts: { path: string };
	get_draft: { path: string };
	get_head_commit_message: { path: string };
	get_merge_base: { path: string; filePath: string; baseOid: string; selection?: MergeBaseSelection | null };
	get_merge_message: { path: string };
	get_merge_sides: { path: string; filePath: string; purpose?: MergeReadPurpose | null };
	get_operation_state: { path: string };
	get_push_target: { path: string };
	get_rebase_todo: { path: string; target: RebasePreviewTarget };
	get_status: { path: string };
	get_user_name: { path: string };
	get_wip_diff_stats: { path: string };
	git_fetch: { path: string };
	git_fetch_background: { path: string; intervalMs?: number | null };
	git_pull: { path: string; strategy?: PullStrategy | null };
	git_push: { path: string };
	git_push_force: { path: string; remote: RemoteName; branch: BranchName };
	git_push_publish: { path: string; remote: RemoteName; branch: BranchName };
	head_oid: { path: string };
	highlight_merge_output: { filePath: string; text: string };
	history_press: { path: string; side: RevSpec; filePath: GitPath; first: number; last: number; ignoreWhitespace: boolean; shownId?: string | null };
	line_credits: { path: string; side: RevSpec; filePath: GitPath; first: number; last: number; ignoreWhitespace: boolean; shownId?: string | null; ignoreLists: IgnoreLists; detection: Detection };
	line_history: { path: string; commit: CommitId; filePath: GitPath; lines: LineSpan; skip: number };
	list_commit_files: { path: string; oid: CommitId };
	list_compare_files: { path: string; baseOid?: CommitId | null; targetOid: CommitId };
	list_refs: { path: string };
	list_remotes: { path: string };
	list_stashes: { path: string };
	list_tracked_files: { path: string };
	machine_folder: { machine: string; folder?: string | null };
	machine_recent_repositories: { machine: string };
	mark_conflicts_resolved: { path: string; files: ReadonlyArray<ConfirmedFile> };
	mark_replies_seen: { path: string; ids: ReadonlyArray<ReplyId> };
	merge_abort: { path: string };
	merge_branch_begin: { path: string; branch: string };
	merge_continue: { path: string; message?: string | null };
	open_current_file: { path: string; filePath: string };
	open_repo: { path: string };
	perf_append: { lines: ReadonlyArray<string> };
	prefs_get: { key: string };
	prefs_set: { key: string; value: unknown };
	prefs_set_tabs: { writer: number, revision: number, tabs: unknown, tabGroups: unknown, activeTabId: string, };
	prepare_mark_resolved: { path: string; filePaths: ReadonlyArray<string> };
	publish_branch: { path: string; branch: BranchName };
	push_branch: { path: string; branch: BranchName };
	push_tag: { path: string; remote: RemoteName; tagName: TagName };
	read_review: { path: string; reviewId: ReviewId };
	read_reviews: { path: string };
	rebase_abort: { path: string };
	rebase_branch: { path: string; ontoBranch: string };
	rebase_continue: { path: string; message?: string | null };
	rebase_skip: { path: string };
	reconnect_machine: { machine: string };
	redo_branch_delete: { path: string; branchName: BranchName; expectedTip: CommitId };
	redo_commit: { path: string; undoneOid: CommitId; expectedHeadOid: CommitId; expectedRepoPath: string };
	refresh_commit_graph: { path: string; loaded: number; shownRevision?: number | null };
	refresh_thread_ref_staleness: { path: string };
	refresh_thread_staleness: { path: string };
	remove_review_commit: { path: string; oid: CommitId };
	rename_branch: { path: string; oldName: BranchName; newName: string };
	rename_review: { path: string; reviewId: ReviewId; title: string };
	render_comment_preview: { text: string };
	render_markdown_diff: { path: string; assetRepo: string; filePath: string; oldPath?: string | null; beforeRev: RevSpec; afterRev: RevSpec; ignoreWhitespace: boolean; contextLines: number };
	reset_to_commit: { path: string; oid: CommitId; mode: ResetMode };
	resolve_commit_hashes: { path: string; hashes: ReadonlyArray<string> };
	resolve_ref: { path: string; refName: string };
	resolve_thread_refs: { path: string; reviewId?: ReviewId | null };
	resolve_threads: { path: string; reviewId?: ReviewId | null };
	restore_branch: { path: string; deletion: number; seenHeadOid?: CommitId | null };
	revert_abort: { path: string };
	revert_commit_begin: { path: string; oid: CommitId };
	revert_continue: { path: string; message?: string | null };
	save_draft: { path: string; text: string; anchor?: Anchor | null; wholeFile: boolean };
	save_merge_result: { path: string; filePath: string; content: string; expectedRevision: string };
	search_commits: { path: string; query: string; revision: number };
	seed_review_range: { path: string; baseOid: CommitId; tipOid: CommitId };
	send_review: { path: string; reviewId: ReviewId };
	set_active_review: { path: string; reviewId: ReviewId };
	set_ref_visibility: { path: string; visibility: RefVisibility; loaded: number };
	set_thread_state: { path: string; id: ThreadId; next: ThreadState };
	set_traffic_light_zoom: { zoom: number };
	stage_all: { path: string };
	stage_file: { path: string; filePath: GitPath };
	stage_files: { path: string; filePaths: ReadonlyArray<GitPath> };
	stage_hunk: { path: string; filePath: string; hunk: ShownHunk; options?: DiffRequestOptions | null };
	stage_lines: { path: string; filePath: string; hunk: ShownHunk; lineIndices: ReadonlyArray<number>; options?: DiffRequestOptions | null };
	start_interactive_rebase: { path: string; source: RebaseSource; baseOid?: CommitId | null; todoItems: ReadonlyArray<RebaseTodoAction> };
	stash_apply: { path: string; oid: CommitId };
	stash_drop: { path: string; oid: CommitId };
	stash_pop: { path: string; oid: CommitId };
	stash_save: { path: string; message: string };
	unarchive_review: { path: string; reviewId: ReviewId };
	undo_commit: { path: string; expectedHeadOid: CommitId };
	unstage_all: { path: string };
	unstage_file: { path: string; filePath: GitPath };
	unstage_files: { path: string; filePaths: ReadonlyArray<GitPath> };
	unstage_hunk: { path: string; filePath: string; hunk: ShownHunk; options?: DiffRequestOptions | null };
	unstage_lines: { path: string; filePath: string; hunk: ShownHunk; lineIndices: ReadonlyArray<number>; options?: DiffRequestOptions | null };
	updates_abort: { token: UpdatePermit };
	updates_download: { version: string };
	updates_drained: { token: UpdatePermit };
	updates_enable: { enabled: boolean };
	updates_install: { version: string; token: UpdatePermit };
	updates_prepare: { version: string };
}
