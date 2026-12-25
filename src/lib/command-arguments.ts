// Written by `just command-types` from the parameters the Rust commands declare. Change
// the Rust command and run it again.

import type { Anchor, BranchName, CommitId, ConfirmedFile, Draft, LineSpan, ObjectId, RebaseSource, RemoteName, ReplyId, ReviewId, ThreadId, ThreadState, UpdatePermit } from "./command-replies.js";

/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;

export type Delivery = "send" | "hold";

export type Detection = { 
/**
 * Changes that only changed whitespace (`-w`).
 */
readonly ignoreWhitespace: boolean, 
/**
 * Lines moved or copied within the file (`-M`).
 */
readonly moves: boolean, 
/**
 * Lines moved or copied from other files the same commit changed (`-C`).
 */
readonly copies: boolean, };

export type DiffRequestOptions = { readonly contextLines: number, readonly ignoreWhitespace: boolean, readonly showFullFile: boolean, };

export type GitPath = string | ReadonlyArray<number>;

export type IgnoreLists = "applied" | "leftOut";

export type MergeBaseSelection = { readonly ordinal: number, readonly ours: ReadonlyArray<string>, readonly theirs: ReadonlyArray<string>, };

export type MergeReadPurpose = "editor" | "resolution";

export type NewMessage = { readonly subject: string, readonly body: string | null, };

export type PullStrategy = "ff" | "ff-only" | "rebase";

export type RebaseAction = "pick" | "reword" | "squash" | "drop";

export type RebasePreviewTarget = { readonly "kind": "commit", readonly oid: CommitId, } | { readonly "kind": "branch", readonly refName: string, };

export type RebaseTodoAction = { readonly oid: CommitId, readonly action: RebaseAction, readonly newMessage: string | null, };

export type RefVisibility = { 
/**
 * Full ref names, as `RefLabel::name` carries them.
 */
readonly hiddenRefs: ReadonlyArray<string>, 
/**
 * Stash commit OIDs in hex. A stash has no stable name, so it is keyed by its commit.
 */
readonly hiddenStashes: ReadonlyArray<string>, };

export type ResetMode = "soft" | "mixed" | "hard";

export type RevSpec = { readonly "type": "workingTree" } | { readonly "type": "index" } | { readonly "type": "head" } | { readonly "type": "empty" } | { readonly "type": "commit", readonly oid: CommitId, };

export type ShownHunk = { readonly old_start: number, readonly fingerprint: string, };

export type SnapshotKind = "workdir" | "index";

export type TagName = string & { readonly [kind]: "TagName" };

export type WorktreeRemoval = { readonly name: string, readonly path: string, readonly go_ahead: boolean, };

export interface CommandArguments {
	readonly add_commit_thread: { readonly path: string; readonly commitOid: CommitId; readonly text: string; readonly delivery: Delivery };
	readonly add_current_file_thread: { readonly path: string; readonly filePath: string; readonly startLine: number; readonly endLine: number; readonly text: string; readonly delivery: Delivery; readonly wholeFile: boolean };
	readonly add_reply: { readonly path: string; readonly threadId: ThreadId; readonly text: string; readonly delivery: Delivery };
	readonly add_review_commit: { readonly path: string; readonly oid: CommitId };
	readonly add_thread: { readonly path: string; readonly text: string; readonly anchor: Anchor; readonly cachedExcerpt: string; readonly delivery: Delivery; readonly wholeFile: boolean };
	readonly amend_commit: { readonly path: string; readonly message?: NewMessage | null; readonly expectedHeadOid: CommitId };
	readonly archive_review: { readonly path: string; readonly reviewId: ReviewId };
	readonly branch_hold: { readonly path: string; readonly branchName: BranchName };
	readonly can_take_sides: { readonly path: string; readonly filePath: string };
	readonly cancel_remote_op: { readonly path: string };
	readonly canonical_repo_path: { readonly path: string };
	readonly check_undo_available: { readonly path: string };
	readonly checkout_branch: { readonly path: string; readonly branchName: BranchName };
	readonly checkout_commit: { readonly path: string; readonly oid: CommitId };
	readonly checkout_remote_branch: { readonly path: string; readonly remoteRef: string };
	readonly cherry_pick: { readonly path: string; readonly oid: CommitId };
	readonly cherry_pick_abort: { readonly path: string };
	readonly cherry_pick_continue: { readonly path: string; readonly message?: string | null };
	readonly close_repo: { readonly path: string };
	readonly commit_stat: { readonly path: string; readonly oid: CommitId };
	readonly commits_only_on_branch: { readonly path: string; readonly branchName: BranchName };
	readonly compare_stat: { readonly path: string; readonly baseOid?: CommitId | null; readonly targetOid: CommitId };
	readonly create_branch: { readonly path: string; readonly name: string; readonly fromOid?: CommitId | null };
	readonly create_commit: { readonly path: string; readonly subject: string; readonly body?: string | null };
	readonly create_review: { readonly path: string; readonly title?: string | null };
	readonly create_tag: { readonly path: string; readonly oid: CommitId; readonly tagName: string; readonly message: string };
	readonly delete_branch: { readonly path: string; readonly branchName: BranchName; readonly worktree?: WorktreeRemoval | null };
	readonly delete_draft: { readonly path: string };
	readonly delete_remote_branch: { readonly path: string; readonly branchName: string };
	readonly delete_remote_tag: { readonly path: string; readonly remote: RemoteName; readonly tagName: TagName };
	readonly delete_reply: { readonly path: string; readonly id: ReplyId };
	readonly delete_review: { readonly path: string; readonly reviewId: ReviewId };
	readonly delete_tag: { readonly path: string; readonly tagName: TagName };
	readonly delete_thread: { readonly path: string; readonly id: ThreadId };
	readonly diff_commit_file: { readonly path: string; readonly oid: CommitId; readonly filePath: GitPath; readonly options: DiffRequestOptions };
	readonly diff_compare_file: { readonly path: string; readonly baseOid?: CommitId | null; readonly targetOid: CommitId; readonly filePath: GitPath; readonly options: DiffRequestOptions };
	readonly diff_staged: { readonly path: string; readonly filePath: string; readonly options: DiffRequestOptions };
	readonly diff_unstaged: { readonly path: string; readonly filePath: string; readonly options: DiffRequestOptions };
	readonly discard_all: { readonly path: string; readonly filePaths: ReadonlyArray<GitPath> };
	readonly discard_file: { readonly path: string; readonly filePath: GitPath };
	readonly discard_files: { readonly path: string; readonly filePaths: ReadonlyArray<GitPath> };
	readonly discard_hunk: { readonly path: string; readonly filePath: string; readonly hunk: ShownHunk; readonly options?: DiffRequestOptions | null };
	readonly discard_lines: { readonly path: string; readonly filePath: string; readonly hunk: ShownHunk; readonly lineIndices: ReadonlyArray<number>; readonly options?: DiffRequestOptions | null };
	readonly edit_reply: { readonly path: string; readonly id: ReplyId; readonly text: string };
	readonly edit_thread: { readonly path: string; readonly id: ThreadId; readonly text: string };
	readonly enclosing_repository: { readonly path: string };
	readonly ensure_review_snapshot: { readonly path: string; readonly kind: SnapshotKind };
	readonly fast_forward_to: { readonly path: string; readonly targetOid: CommitId };
	readonly file_history: { readonly path: string; readonly commit: CommitId; readonly filePath: GitPath; readonly skip: number };
	readonly file_history_starts: { readonly path: string; readonly side: RevSpec; readonly filePath: GitPath };
	readonly file_version: { readonly path: string; readonly oid: CommitId; readonly filePath: GitPath; readonly options: DiffRequestOptions };
	readonly force_close_repo: { readonly path: string };
	readonly generate_review_doc: { readonly path: string; readonly reviewId: ReviewId; readonly threadIds: ReadonlyArray<ThreadId> };
	readonly get_commit_detail: { readonly path: string; readonly oid: CommitId };
	readonly get_commit_graph: { readonly path: string; readonly offset: number; readonly loaded?: number | null; readonly through?: CommitId | null; readonly revision?: number | null };
	readonly get_commit_stats: { readonly path: string; readonly offset: number; readonly count?: number | null; readonly revision?: number | null };
	readonly get_draft: { readonly path: string };
	readonly get_head_commit_message: { readonly path: string };
	readonly get_merge_base: { readonly path: string; readonly filePath: string; readonly baseOid: ObjectId; readonly selection?: MergeBaseSelection | null };
	readonly get_merge_message: { readonly path: string };
	readonly get_merge_sides: { readonly path: string; readonly filePath: string; readonly purpose?: MergeReadPurpose | null };
	readonly get_operation_state: { readonly path: string };
	readonly get_push_target: { readonly path: string };
	readonly get_rebase_todo: { readonly path: string; readonly target: RebasePreviewTarget };
	readonly get_status: { readonly path: string };
	readonly get_user_name: { readonly path: string };
	readonly get_wip_diff_stats: { readonly path: string };
	readonly git_fetch: { readonly path: string };
	readonly git_fetch_background: { readonly path: string; readonly intervalMs?: number | null };
	readonly git_pull: { readonly path: string; readonly strategy?: PullStrategy | null };
	readonly git_push: { readonly path: string };
	readonly git_push_force: { readonly path: string; readonly remote: RemoteName; readonly branch: BranchName };
	readonly git_push_publish: { readonly path: string; readonly remote: RemoteName; readonly branch: BranchName };
	readonly head_oid: { readonly path: string };
	readonly highlight_merge_output: { readonly filePath: string; readonly text: string };
	readonly history_press: { readonly path: string; readonly side: RevSpec; readonly filePath: GitPath; readonly first: number; readonly last: number; readonly ignoreWhitespace: boolean; readonly shownId?: ObjectId | null };
	readonly is_worktree_dirty: { readonly path: string };
	readonly line_credits: { readonly path: string; readonly side: RevSpec; readonly filePath: GitPath; readonly first: number; readonly last: number; readonly ignoreWhitespace: boolean; readonly shownId?: ObjectId | null; readonly ignoreLists: IgnoreLists; readonly detection: Detection };
	readonly line_history: { readonly path: string; readonly commit: CommitId; readonly filePath: GitPath; readonly lines: LineSpan; readonly skip: number };
	readonly list_commit_files: { readonly path: string; readonly oid: CommitId };
	readonly list_compare_files: { readonly path: string; readonly baseOid?: CommitId | null; readonly targetOid: CommitId };
	readonly list_refs: { readonly path: string };
	readonly list_remotes: { readonly path: string };
	readonly list_stashes: { readonly path: string };
	readonly list_tracked_files: { readonly path: string };
	readonly machine_folder: { readonly machine: string; readonly folder?: string | null };
	readonly machine_recent_repositories: { readonly machine: string };
	readonly mark_conflicts_resolved: { readonly path: string; readonly files: ReadonlyArray<ConfirmedFile> };
	readonly mark_replies_seen: { readonly path: string; readonly ids: ReadonlyArray<ReplyId> };
	readonly merge_abort: { readonly path: string };
	readonly merge_branch_begin: { readonly path: string; readonly branch: string };
	readonly merge_continue: { readonly path: string; readonly message?: string | null };
	readonly open_current_file: { readonly path: string; readonly filePath: string };
	readonly open_repo: { readonly path: string };
	readonly perf_append: { readonly lines: ReadonlyArray<string> };
	readonly prefs_get: { readonly key: string };
	readonly prefs_set: { readonly key: string; readonly value: unknown };
	readonly prefs_set_tabs: { readonly writer: number, readonly revision: number, readonly tabs: unknown, readonly tabGroups: unknown, readonly activeTabId: string, };
	readonly prepare_mark_resolved: { readonly path: string; readonly filePaths: ReadonlyArray<string> };
	readonly publish_branch: { readonly path: string; readonly branch: BranchName };
	readonly push_branch: { readonly path: string; readonly branch: BranchName };
	readonly push_tag: { readonly path: string; readonly remote: RemoteName; readonly tagName: TagName };
	readonly read_review: { readonly path: string; readonly reviewId: ReviewId };
	readonly read_reviews: { readonly path: string };
	readonly rebase_abort: { readonly path: string };
	readonly rebase_branch: { readonly path: string; readonly ontoBranch: string };
	readonly rebase_continue: { readonly path: string; readonly message?: string | null };
	readonly rebase_skip: { readonly path: string };
	readonly reconnect_machine: { readonly machine: string };
	readonly redo_branch_delete: { readonly path: string; readonly branchName: BranchName; readonly expectedTip: CommitId };
	readonly redo_commit: { readonly path: string; readonly undoneOid: CommitId; readonly expectedHeadOid: CommitId; readonly expectedRepoPath: string };
	readonly refresh_commit_graph: { readonly path: string; readonly loaded: number; readonly shownRevision?: number | null };
	readonly refresh_thread_ref_staleness: { readonly path: string };
	readonly refresh_thread_staleness: { readonly path: string };
	readonly remove_review_commit: { readonly path: string; readonly oid: CommitId };
	readonly rename_branch: { readonly path: string; readonly oldName: BranchName; readonly newName: string };
	readonly rename_review: { readonly path: string; readonly reviewId: ReviewId; readonly title: string };
	readonly render_comment_preview: { readonly text: string };
	readonly render_markdown_diff: { readonly path: string; readonly assetRepo: string; readonly filePath: string; readonly oldPath?: string | null; readonly beforeRev: RevSpec; readonly afterRev: RevSpec; readonly ignoreWhitespace: boolean; readonly contextLines: number };
	readonly reset_to_commit: { readonly path: string; readonly oid: CommitId; readonly mode: ResetMode };
	readonly resolve_commit_hashes: { readonly path: string; readonly hashes: ReadonlyArray<string> };
	readonly resolve_ref: { readonly path: string; readonly refName: string };
	readonly resolve_thread_refs: { readonly path: string; readonly reviewId?: ReviewId | null };
	readonly resolve_threads: { readonly path: string; readonly reviewId?: ReviewId | null };
	readonly restore_branch: { readonly path: string; readonly deletion: number; readonly seenHeadOid?: CommitId | null };
	readonly revert_abort: { readonly path: string };
	readonly revert_commit_begin: { readonly path: string; readonly oid: CommitId };
	readonly revert_continue: { readonly path: string; readonly message?: string | null };
	readonly save_draft: { readonly path: string; readonly draft: Draft };
	readonly save_merge_result: { readonly path: string; readonly filePath: string; readonly content: string; readonly expectedRevision: string };
	readonly search_commits: { readonly path: string; readonly query: string; readonly revision: number };
	readonly seed_review_range: { readonly path: string; readonly baseOid: CommitId; readonly tipOid: CommitId };
	readonly send_review: { readonly path: string; readonly reviewId: ReviewId };
	readonly set_active_review: { readonly path: string; readonly reviewId: ReviewId };
	readonly set_ref_visibility: { readonly path: string; readonly visibility: RefVisibility; readonly loaded: number };
	readonly set_thread_state: { readonly path: string; readonly id: ThreadId; readonly next: ThreadState };
	readonly set_traffic_light_zoom: { readonly zoom: number };
	readonly stage_all: { readonly path: string };
	readonly stage_file: { readonly path: string; readonly filePath: GitPath };
	readonly stage_files: { readonly path: string; readonly filePaths: ReadonlyArray<GitPath> };
	readonly stage_hunk: { readonly path: string; readonly filePath: string; readonly hunk: ShownHunk; readonly options?: DiffRequestOptions | null };
	readonly stage_lines: { readonly path: string; readonly filePath: string; readonly hunk: ShownHunk; readonly lineIndices: ReadonlyArray<number>; readonly options?: DiffRequestOptions | null };
	readonly start_interactive_rebase: { readonly path: string; readonly source: RebaseSource; readonly baseOid?: CommitId | null; readonly todoItems: ReadonlyArray<RebaseTodoAction> };
	readonly stash_apply: { readonly path: string; readonly oid: CommitId };
	readonly stash_drop: { readonly path: string; readonly oid: CommitId };
	readonly stash_pop: { readonly path: string; readonly oid: CommitId };
	readonly stash_save: { readonly path: string; readonly message: string };
	readonly unarchive_review: { readonly path: string; readonly reviewId: ReviewId };
	readonly undo_commit: { readonly path: string; readonly expectedHeadOid: CommitId };
	readonly unstage_all: { readonly path: string };
	readonly unstage_file: { readonly path: string; readonly filePath: GitPath };
	readonly unstage_files: { readonly path: string; readonly filePaths: ReadonlyArray<GitPath> };
	readonly unstage_hunk: { readonly path: string; readonly filePath: string; readonly hunk: ShownHunk; readonly options?: DiffRequestOptions | null };
	readonly unstage_lines: { readonly path: string; readonly filePath: string; readonly hunk: ShownHunk; readonly lineIndices: ReadonlyArray<number>; readonly options?: DiffRequestOptions | null };
	readonly updates_abort: { readonly token: UpdatePermit };
	readonly updates_download: { readonly version: string };
	readonly updates_drained: { readonly token: UpdatePermit };
	readonly updates_enable: { readonly enabled: boolean };
	readonly updates_install: { readonly version: string; readonly token: UpdatePermit };
	readonly updates_prepare: { readonly version: string };
}
