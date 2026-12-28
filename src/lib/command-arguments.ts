// Written by `just command-types` from the parameters the Rust commands declare. Change
// the Rust command and run it again.

import type { Anchor, BranchName, CommitId, ConfirmedFile, Draft, GraphRevision, LineSpan, ObjectId, RebaseSource, RemoteName, ReplyId, ReviewId, ThreadId, ThreadState, UpdatePermit } from "./command-replies.js";

/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;

export type Delivery = "send" | "hold";

export type Detection = { readonly ignoreWhitespace: boolean, readonly moves: boolean, readonly copies: boolean, };

export type DiffRequestOptions = { readonly contextLines: number, readonly ignoreWhitespace: boolean, readonly showFullFile: boolean, };

export type EditsInTheWay = "refuse" | "autostash";

export type GitPath = string | ReadonlyArray<number>;

export type IgnoreLists = "applied" | "leftOut";

export type MergeBaseSelection = { readonly ordinal: number, readonly ours: ReadonlyArray<string>, readonly theirs: ReadonlyArray<string>, };

export type MergeReadPurpose = "editor" | "resolution";

export type NewMessage = { readonly subject: string, readonly body: string | null, };

export type PullStrategy = "ff" | "ff-only" | "rebase";

export type RebaseAction = "pick" | "reword" | "squash" | "drop";

export type RebasePreviewTarget = { readonly "kind": "commit", readonly oid: CommitId, } | { readonly "kind": "branch", readonly refName: RefName, };

export type RebaseTodoAction = { readonly oid: CommitId, readonly action: RebaseAction, readonly newMessage: string | null, };

export type RefName = string;

export type RefVisibility = { readonly hiddenRefs: ReadonlyArray<string>, 
/**
 * Stash commit OIDs in hex. A stash has no stable name, so it is keyed by its commit.
 */
readonly hiddenStashes: ReadonlyArray<string>, };

export type RepoPath = string;

export type ResetMode = "soft" | "mixed" | "hard";

export type RevSpec = { readonly "type": "workingTree" } | { readonly "type": "index" } | { readonly "type": "head" } | { readonly "type": "empty" } | { readonly "type": "commit", readonly oid: CommitId, };

export type ShownHunk = { readonly old_start: number, readonly fingerprint: string, };

export type SnapshotKind = "workdir" | "index";

export type TagName = string & { readonly [kind]: "TagName" };

export type WorktreeRemoval = { readonly name: string, readonly path: string, readonly go_ahead: boolean, };

export interface CommandArguments {
	readonly add_commit_thread: { readonly path: RepoPath; readonly commitOid: CommitId; readonly text: string; readonly delivery: Delivery };
	readonly add_current_file_thread: { readonly path: RepoPath; readonly filePath: string; readonly startLine: number; readonly endLine: number; readonly text: string; readonly delivery: Delivery; readonly wholeFile: boolean };
	readonly add_reply: { readonly path: RepoPath; readonly threadId: ThreadId; readonly text: string; readonly delivery: Delivery };
	readonly add_review_commit: { readonly path: RepoPath; readonly oid: CommitId };
	readonly add_thread: { readonly path: RepoPath; readonly text: string; readonly anchor: Anchor; readonly cachedExcerpt: string; readonly delivery: Delivery; readonly wholeFile: boolean };
	readonly amend_commit: { readonly path: RepoPath; readonly message: NewMessage | null; readonly expectedHeadOid: CommitId };
	readonly archive_review: { readonly path: RepoPath; readonly reviewId: ReviewId };
	readonly blame_settings: { readonly path: RepoPath };
	readonly branch_hold: { readonly path: RepoPath; readonly branchName: BranchName };
	readonly can_take_sides: { readonly path: RepoPath; readonly filePath: string };
	readonly cancel_remote_op: { readonly path: RepoPath };
	readonly canonical_repo_path: { readonly path: RepoPath };
	readonly checkout_branch: { readonly path: RepoPath; readonly branchName: BranchName; readonly editsInTheWay: EditsInTheWay };
	readonly checkout_commit: { readonly path: RepoPath; readonly oid: CommitId; readonly editsInTheWay: EditsInTheWay };
	readonly checkout_remote_branch: { readonly path: RepoPath; readonly remoteRef: RefName; readonly editsInTheWay: EditsInTheWay };
	readonly cherry_pick: { readonly path: RepoPath; readonly oid: CommitId };
	readonly cherry_pick_abort: { readonly path: RepoPath };
	readonly cherry_pick_continue: { readonly path: RepoPath; readonly message: string | null };
	readonly close_repo: { readonly path: RepoPath };
	readonly commit_stat: { readonly path: RepoPath; readonly oid: CommitId };
	readonly commit_to_undo: { readonly path: RepoPath };
	readonly commits_left_behind: { readonly path: RepoPath; readonly to: CommitId | null };
	readonly commits_only_on_branch: { readonly path: RepoPath; readonly branchName: BranchName };
	readonly compare_stat: { readonly path: RepoPath; readonly baseOid: CommitId | null; readonly targetOid: CommitId };
	readonly create_branch: { readonly path: RepoPath; readonly name: string; readonly fromOid: CommitId | null; readonly editsInTheWay: EditsInTheWay };
	readonly create_commit: { readonly path: RepoPath; readonly subject: string; readonly body: string | null };
	readonly create_review: { readonly path: RepoPath };
	readonly create_tag: { readonly path: RepoPath; readonly oid: CommitId; readonly tagName: string; readonly message: string };
	readonly delete_branch: { readonly path: RepoPath; readonly branchName: BranchName; readonly worktree: WorktreeRemoval | null };
	readonly delete_draft: { readonly path: RepoPath };
	readonly delete_remote_branch: { readonly path: RepoPath; readonly branchName: RefName };
	readonly delete_remote_tag: { readonly path: RepoPath; readonly remote: RemoteName; readonly tagName: TagName };
	readonly delete_reply: { readonly path: RepoPath; readonly id: ReplyId };
	readonly delete_review: { readonly path: RepoPath; readonly reviewId: ReviewId };
	readonly delete_tag: { readonly path: RepoPath; readonly tagName: TagName };
	readonly delete_thread: { readonly path: RepoPath; readonly id: ThreadId };
	readonly diff_commit_file: { readonly path: RepoPath; readonly oid: CommitId; readonly filePath: GitPath; readonly options: DiffRequestOptions };
	readonly diff_compare_file: { readonly path: RepoPath; readonly baseOid: CommitId | null; readonly targetOid: CommitId; readonly filePath: GitPath; readonly options: DiffRequestOptions };
	readonly diff_staged: { readonly path: RepoPath; readonly filePath: string; readonly options: DiffRequestOptions };
	readonly diff_unstaged: { readonly path: RepoPath; readonly filePath: string; readonly options: DiffRequestOptions };
	readonly discard_all: { readonly path: RepoPath; readonly filePaths: ReadonlyArray<GitPath> };
	readonly discard_file: { readonly path: RepoPath; readonly filePath: GitPath };
	readonly discard_files: { readonly path: RepoPath; readonly filePaths: ReadonlyArray<GitPath> };
	readonly discard_hunk: { readonly path: RepoPath; readonly filePath: string; readonly hunk: ShownHunk; readonly options: DiffRequestOptions };
	readonly discard_lines: { readonly path: RepoPath; readonly filePath: string; readonly hunk: ShownHunk; readonly lineIndices: ReadonlyArray<number>; readonly options: DiffRequestOptions };
	readonly edit_reply: { readonly path: RepoPath; readonly id: ReplyId; readonly text: string };
	readonly edit_thread: { readonly path: RepoPath; readonly id: ThreadId; readonly text: string };
	readonly enclosing_repository: { readonly path: string };
	readonly ensure_review_snapshot: { readonly path: RepoPath; readonly kind: SnapshotKind };
	readonly fast_forward_to: { readonly path: RepoPath; readonly targetOid: CommitId };
	readonly file_history: { readonly path: RepoPath; readonly commit: CommitId; readonly filePath: GitPath; readonly skip: number };
	readonly file_history_starts: { readonly path: RepoPath; readonly side: RevSpec; readonly filePath: GitPath };
	readonly file_version: { readonly path: RepoPath; readonly oid: CommitId; readonly filePath: GitPath; readonly options: DiffRequestOptions };
	readonly force_close_repo: { readonly path: RepoPath };
	readonly generate_review_doc: { readonly path: RepoPath; readonly reviewId: ReviewId; readonly threadIds: ReadonlyArray<ThreadId> };
	readonly get_commit_detail: { readonly path: RepoPath; readonly oid: CommitId };
	readonly get_commit_graph: { readonly path: RepoPath; readonly offset: number; readonly through: CommitId | null; readonly revision: GraphRevision | null };
	readonly get_commit_stats: { readonly path: RepoPath; readonly offset: number; readonly count: number; readonly revision: GraphRevision };
	readonly get_draft: { readonly path: RepoPath };
	readonly get_graph_prefix: { readonly path: RepoPath; readonly loaded: number };
	readonly get_head_commit_message: { readonly path: RepoPath };
	readonly get_merge_base: { readonly path: RepoPath; readonly filePath: string; readonly baseOid: ObjectId; readonly selection: MergeBaseSelection };
	readonly get_merge_message: { readonly path: RepoPath };
	readonly get_merge_sides: { readonly path: RepoPath; readonly filePath: string; readonly purpose: MergeReadPurpose };
	readonly get_operation_state: { readonly path: RepoPath };
	readonly get_push_target: { readonly path: RepoPath };
	readonly get_rebase_todo: { readonly path: RepoPath; readonly target: RebasePreviewTarget };
	readonly get_status: { readonly path: RepoPath; readonly ignoreWhitespace: boolean };
	readonly get_user_name: { readonly path: RepoPath };
	readonly get_wip_diff_stats: { readonly path: RepoPath };
	readonly git_fetch: { readonly path: RepoPath };
	readonly git_fetch_background: { readonly path: RepoPath; readonly intervalMs: number };
	readonly git_pull: { readonly path: RepoPath; readonly strategy: PullStrategy | null };
	readonly git_push: { readonly path: RepoPath };
	readonly git_push_force: { readonly path: RepoPath; readonly remote: RemoteName; readonly branch: BranchName };
	readonly git_push_publish: { readonly path: RepoPath; readonly remote: RemoteName; readonly branch: BranchName };
	readonly head_oid: { readonly path: RepoPath };
	readonly highlight_merge_output: { readonly filePath: string; readonly text: string };
	readonly history_press: { readonly path: RepoPath; readonly side: RevSpec; readonly filePath: GitPath; readonly lines: LineSpan; readonly ignoreWhitespace: boolean; readonly shownId: ObjectId | null };
	readonly is_worktree_dirty: { readonly path: RepoPath };
	readonly line_credits: { readonly path: RepoPath; readonly side: RevSpec; readonly filePath: GitPath; readonly lines: LineSpan; readonly ignoreWhitespace: boolean; readonly shownId: ObjectId | null; readonly ignoreLists: IgnoreLists; readonly detection: Detection };
	readonly line_history: { readonly path: RepoPath; readonly commit: CommitId; readonly filePath: GitPath; readonly lines: LineSpan; readonly skip: number };
	readonly list_commit_files: { readonly path: RepoPath; readonly oid: CommitId };
	readonly list_compare_files: { readonly path: RepoPath; readonly baseOid: CommitId | null; readonly targetOid: CommitId };
	readonly list_refs: { readonly path: RepoPath };
	readonly list_remotes: { readonly path: RepoPath };
	readonly list_stashes: { readonly path: RepoPath };
	readonly list_tracked_files: { readonly path: RepoPath };
	readonly machine_folder: { readonly machine: string; readonly folder: string };
	readonly machine_recent_repositories: { readonly machine: string };
	readonly mark_conflicts_resolved: { readonly path: RepoPath; readonly files: ReadonlyArray<ConfirmedFile> };
	readonly mark_replies_seen: { readonly path: RepoPath; readonly ids: ReadonlyArray<ReplyId> };
	readonly merge_abort: { readonly path: RepoPath };
	readonly merge_branch_begin: { readonly path: RepoPath; readonly branch: RefName };
	readonly merge_continue: { readonly path: RepoPath; readonly message: string };
	readonly open_current_file: { readonly path: RepoPath; readonly filePath: string };
	readonly open_repo: { readonly path: RepoPath };
	readonly perf_append: { readonly lines: ReadonlyArray<string> };
	readonly prefs_get: { readonly key: string };
	readonly prefs_set: { readonly key: string; readonly value: unknown };
	readonly prefs_set_tabs: { readonly writer: number, readonly revision: number, readonly tabs: unknown, readonly tabGroups: unknown, readonly activeTabId: string, };
	readonly prepare_mark_resolved: { readonly path: RepoPath; readonly filePaths: ReadonlyArray<string> };
	readonly publish_branch: { readonly path: RepoPath; readonly branch: BranchName };
	readonly push_branch: { readonly path: RepoPath; readonly branch: BranchName };
	readonly push_tag: { readonly path: RepoPath; readonly remote: RemoteName; readonly tagName: TagName };
	readonly read_review: { readonly path: RepoPath; readonly reviewId: ReviewId };
	readonly read_reviews: { readonly path: RepoPath };
	readonly rebase_abort: { readonly path: RepoPath };
	readonly rebase_branch: { readonly path: RepoPath; readonly ontoBranch: RefName };
	readonly rebase_continue: { readonly path: RepoPath; readonly message: string | null };
	readonly rebase_skip: { readonly path: RepoPath };
	readonly reconnect_machine: { readonly machine: string };
	readonly redo_branch_delete: { readonly path: RepoPath; readonly branchName: BranchName; readonly expectedTip: CommitId };
	readonly redo_commit: { readonly path: RepoPath; readonly undoneOid: CommitId; readonly expectedHeadOid: CommitId };
	readonly refresh_commit_graph: { readonly path: RepoPath; readonly loaded: number; readonly shownRevision: GraphRevision };
	readonly refresh_thread_ref_staleness: { readonly path: RepoPath };
	readonly refresh_thread_staleness: { readonly path: RepoPath };
	readonly remove_review_commit: { readonly path: RepoPath; readonly oid: CommitId };
	readonly rename_branch: { readonly path: RepoPath; readonly oldName: BranchName; readonly newName: string };
	readonly rename_review: { readonly path: RepoPath; readonly reviewId: ReviewId; readonly title: string };
	readonly render_comment_preview: { readonly text: string };
	readonly render_markdown_diff: { readonly path: RepoPath; readonly assetRepo: RepoPath; readonly filePath: string; readonly oldPath: string | null; readonly beforeRev: RevSpec; readonly afterRev: RevSpec; readonly ignoreWhitespace: boolean; readonly contextLines: number };
	readonly reset_to_commit: { readonly path: RepoPath; readonly oid: CommitId; readonly mode: ResetMode };
	readonly resolve_commit_hashes: { readonly path: RepoPath; readonly hashes: ReadonlyArray<string> };
	readonly resolve_ref: { readonly path: RepoPath; readonly refName: string };
	readonly resolve_thread_refs: { readonly path: RepoPath; readonly reviewId: ReviewId | null };
	readonly resolve_threads: { readonly path: RepoPath; readonly reviewId: ReviewId | null };
	readonly restore_branch: { readonly path: RepoPath; readonly deletion: number; readonly seenHeadOid: CommitId | null };
	readonly revert_abort: { readonly path: RepoPath };
	readonly revert_commit_begin: { readonly path: RepoPath; readonly oid: CommitId };
	readonly revert_continue: { readonly path: RepoPath; readonly message: string | null };
	readonly save_draft: { readonly path: RepoPath; readonly draft: Draft };
	readonly save_merge_result: { readonly path: RepoPath; readonly filePath: string; readonly content: string; readonly expectedRevision: string };
	readonly search_commits: { readonly path: RepoPath; readonly query: string; readonly revision: GraphRevision };
	readonly seed_review_range: { readonly path: RepoPath; readonly baseOid: CommitId; readonly tipOid: CommitId };
	readonly send_review: { readonly path: RepoPath; readonly reviewId: ReviewId };
	readonly set_active_review: { readonly path: RepoPath; readonly reviewId: ReviewId };
	readonly set_ref_visibility: { readonly path: RepoPath; readonly visibility: RefVisibility; readonly loaded: number };
	readonly set_thread_state: { readonly path: RepoPath; readonly id: ThreadId; readonly next: ThreadState };
	readonly set_traffic_light_zoom: { readonly zoom: number };
	readonly stage_all: { readonly path: RepoPath };
	readonly stage_file: { readonly path: RepoPath; readonly filePath: GitPath };
	readonly stage_files: { readonly path: RepoPath; readonly filePaths: ReadonlyArray<GitPath> };
	readonly stage_hunk: { readonly path: RepoPath; readonly filePath: string; readonly hunk: ShownHunk; readonly options: DiffRequestOptions };
	readonly stage_lines: { readonly path: RepoPath; readonly filePath: string; readonly hunk: ShownHunk; readonly lineIndices: ReadonlyArray<number>; readonly options: DiffRequestOptions };
	readonly start_interactive_rebase: { readonly path: RepoPath; readonly source: RebaseSource; readonly baseOid: CommitId | null; readonly todoItems: ReadonlyArray<RebaseTodoAction> };
	readonly stash_apply: { readonly path: RepoPath; readonly oid: CommitId };
	readonly stash_drop: { readonly path: RepoPath; readonly oid: CommitId };
	readonly stash_pop: { readonly path: RepoPath; readonly oid: CommitId };
	readonly stash_save: { readonly path: RepoPath; readonly message: string };
	readonly unarchive_review: { readonly path: RepoPath; readonly reviewId: ReviewId };
	readonly undo_commit: { readonly path: RepoPath; readonly expectedHeadOid: CommitId };
	readonly unstage_all: { readonly path: RepoPath };
	readonly unstage_file: { readonly path: RepoPath; readonly filePath: GitPath };
	readonly unstage_files: { readonly path: RepoPath; readonly filePaths: ReadonlyArray<GitPath> };
	readonly unstage_hunk: { readonly path: RepoPath; readonly filePath: string; readonly hunk: ShownHunk; readonly options: DiffRequestOptions };
	readonly unstage_lines: { readonly path: RepoPath; readonly filePath: string; readonly hunk: ShownHunk; readonly lineIndices: ReadonlyArray<number>; readonly options: DiffRequestOptions };
	readonly updates_abort: { readonly token: UpdatePermit };
	readonly updates_download: { readonly version: string };
	readonly updates_drained: { readonly token: UpdatePermit };
	readonly updates_install: { readonly version: string; readonly token: UpdatePermit };
	readonly updates_prepare: { readonly version: string };
}
