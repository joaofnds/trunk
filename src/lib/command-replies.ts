// Written by `just command-types` from the Rust types the commands answer with. Change
// the Rust type and run it again.

import type { Markup } from "./markup.js";

/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;

export type Anchor = { readonly commit_oid: CommitId, readonly file_path: string, readonly source: Source, readonly side: Side, readonly start_line: number, readonly end_line: number, };

export type BlameCommit = { readonly summary: string, readonly author_name: string, readonly author_email: string, readonly author_timestamp: number, readonly committer_name: string, readonly committer_email: string, readonly committer_timestamp: number, 
/**
 * History stops at this commit, as at a shallow clone's edge, so the lines may be
 * older than it.
 */
readonly boundary: boolean, };

export type BlameSettingsVersion = string & { readonly [kind]: "BlameSettingsVersion" };

export type BranchHold = { readonly "kind": "not_held" } | { readonly "kind": "offer", readonly name: string, readonly path: string, } | { readonly "kind": "warn", readonly name: string, readonly path: string, readonly reasons: ReadonlyArray<RemovalRisk>, } | { readonly "kind": "refuse", readonly paths: ReadonlyArray<string>, readonly reason: HoldRefusal, };

export type BranchInfo = { readonly name: BranchName, readonly is_head: boolean, readonly upstream: string | null, readonly ahead: number, readonly behind: number, readonly last_commit_timestamp: number, };

export type BranchName = string & { readonly [kind]: "BranchName" };

export type CameFrom = { readonly old_path: string, readonly old_path_bytes?: ReadonlyArray<number>, readonly edited: boolean, };

export type Change = "New" | "Modified" | "Deleted" | "Renamed" | "Typechange" | "Conflicted";

export type Channel = "human" | "agent";

export type CommandError = { readonly code: ErrorCode, readonly message: string, readonly pull_safety_copy?: CopyAfterPull, readonly working_revision?: string, };

export type CommentResolution = { readonly id: ThreadId, readonly orphan_reason: OrphanReason | null, };

export type CommitDetail = { readonly oid: CommitId, readonly short_oid: string, readonly summary: string, readonly body: string | null, readonly message: string, readonly author_name: string, readonly author_email: string, readonly author_timestamp: number, readonly committer_name: string, readonly committer_email: string, readonly committer_timestamp: number, readonly parent_oids: ReadonlyArray<CommitId>, readonly is_stash: boolean, };

export type CommitId = string;

export type CommitToUndo = { readonly summary: string, };

export type CommittedLines = { readonly commit: CommitId, readonly source_path: string, readonly source_path_bytes?: ReadonlyArray<number>, readonly source_line: number, readonly credit: Credit, readonly before?: FileAtCommit, };

export type Conclusion = { readonly "kind": "committed" } | { readonly "kind": "skipped" } | { readonly "kind": "needs_message" } | { readonly "kind": "stopped" } & ConflictStop;

export type ConfirmedFile = { readonly path: GitPath, readonly revision: string, };

export type ConflictStop = { readonly operation: StoppedOperation, 
/**
 * Where a rebase's own list says to stop, it is the commit git had reached.
 */
readonly commit: CommitId, };

export type ContentPin = { readonly file_path: string, readonly block: string, readonly ordinal: number, readonly start_line: number, readonly end_line: number, };

export type CopyAfterPull = { readonly "kind": "kept", readonly name: string, } | { readonly "kind": "not_saved", readonly why: string, };

export type Credit = "changed" | "passed_over_ignored" | "unblamable";

export type CreditRun = { 
/**
 * Numbered from 1.
 */
readonly line: number, readonly count: number, } & ({ readonly "kind": "committed" } & CommittedLines | { readonly "kind": "uncommitted", readonly change: UncommittedChangeKind, });

export type DeletedBranch = { readonly deletion: number, readonly name: BranchName, readonly tip: CommitId, readonly head_oid: CommitId | null, };

export type DiffHunk = { readonly header: string, readonly old_start: number, readonly old_lines: number, readonly new_start: number, readonly new_lines: number, readonly fingerprint?: string, readonly lines: ReadonlyArray<DiffLine>, };

export type DiffLine = { readonly origin: DiffOrigin, readonly content: string, readonly old_lineno: number | null, readonly new_lineno: number | null, 
/**
 * UTF-16 code units, not bytes: the frontend renders with `content.slice(start,
 * end)`.
 */
readonly spans: ReadonlyArray<MergedSpan>, readonly pairing: LinePairing, };

export type DiffOrigin = "Context" | "Add" | "Delete" | "NoNewline";

export type DiffStat = { readonly insertions: number, readonly deletions: number, readonly files_changed: number, };

export type Draft = { readonly text: string, readonly commit_oid: CommitId | null, readonly lines: FileLines, readonly whole_file: boolean, };

export type EdgeType = "Straight" | "MergeLeft" | "MergeRight" | "ForkLeft" | "ForkRight";

export type EntryThere = { readonly name: string, readonly path: string, readonly repository: boolean, readonly hidden: boolean, 
/**
 * When it last changed, in seconds since the Unix epoch.
 */
readonly modified: number, };

export type ErrorCode = "ambiguous_id" | "amend_stale" | "app_data_dir" | "archived" | "auth_failure" | "autostash_conflict" | "bad_path" | "bad_range" | "bad_request" | "bad_uri" | "bare_repo" | "base_unavailable" | "binary_conflict" | "blame_error" | "blame_ignore_list" | "blame_output" | "blame_rev" | "blame_timeout" | "branch_exists" | "branch_in_worktree" | "branch_not_deleted" | "cancelled" | "cannot_delete_head" | "cannot_separate_changes" | "checkout_error" | "cherry_pick_empty" | "cherry_pick_error" | "commit_error" | "conflict_changed" | "conflict_in_progress" | "conflicted_index" | "connection_ended" | "converted_by_git" | "data_dir_disagreement" | "delete_conflict" | "dirty_workdir" | "file_conflicted" | "file_history_error" | "file_history_output" | "file_history_timeout" | "file_not_found" | "fork_point_error" | "git_ambiguous" | "git_applied" | "git_apply_fail" | "git_auth" | "git_bare_repo" | "git_buf_size" | "git_certificate" | "git_conflict" | "git_directory" | "git_eof" | "git_error" | "git_exists" | "git_hashsum_mismatch" | "git_index_dirty" | "git_invalid" | "git_invalid_spec" | "git_locked" | "git_merge_conflict" | "git_modified" | "git_not_fast_forward" | "git_not_found" | "git_owner" | "git_peel" | "git_timeout" | "git_unborn_branch" | "git_uncommitted" | "git_unmerged" | "git_user" | "graph_changed" | "graph_metadata" | "illegal_transition" | "index_conflict" | "invalid_args" | "invalid_branch_name" | "invalid_oid" | "invalid_path" | "invalid_range" | "invalid_ref" | "invalid_rev" | "io_error" | "json" | "line_apply_failed" | "link_conflict" | "listener_not_answering" | "listener_not_stopped" | "machine_misanswered" | "machine_not_connected" | "machine_refused" | "machine_stopped_partway" | "machine_unreachable" | "machines_unavailable" | "merge_commit" | "merge_error" | "missing_file" | "needs_newer_git" | "no_conflict_regions" | "no_data_dir" | "no_fetch_refspec" | "no_home" | "no_program" | "no_push_target" | "no_remote" | "no_threads" | "no_upstream" | "non_fast_forward" | "not_a_blob" | "not_a_git_repo" | "not_a_remote_branch" | "not_conflicted" | "not_downloaded" | "not_editable" | "not_fast_forward" | "not_found" | "not_on_a_branch" | "not_open" | "nothing_to_stash" | "nothing_to_undo" | "only_whole" | "op_in_progress" | "op_in_progress_local" | "path_escape" | "post_checkout_failed" | "push_declined" | "push_lease_refused" | "push_target_changed" | "read_error" | "rebase_error" | "rebase_has_merge" | "rebase_todo_stale" | "redo_error" | "redo_missing" | "redo_stale" | "relative_folder" | "remote_error" | "remote_not_found" | "remote_unreachable" | "reset_error" | "restore_missing" | "revert_empty" | "revert_error" | "samples" | "serialize" | "settings_not_opened" | "settings_unsupported" | "sharing_not_mapped" | "sharing_refused" | "sharing_unanswered" | "spawn_error" | "stage_failed" | "staged_changes" | "stale_hunk" | "stash_incomplete" | "stash_not_found" | "stash_overlaps_staged" | "stash_overwrites_changes" | "store" | "store_corrupt" | "store_incomplete" | "store_newer" | "tab_session_replaced" | "tag_exists" | "timed_out" | "too_many_hashes" | "unborn_branch" | "unclosed_conflict" | "undo_error" | "undo_stale" | "unreadable_folder" | "unrelated_history" | "unresolved_conflicts" | "unsupported" | "untracked_in_the_way" | "update_active" | "update_busy" | "update_cancelled" | "update_not_installed" | "update_permit_invalid" | "update_record" | "update_saved_data" | "update_stale" | "update_undelivered" | "update_unsupported" | "update_untrusted" | "update_window_state" | "version_changed" | "watch" | "worktree_at_risk" | "worktree_changed" | "worktree_in_use" | "worktree_not_removed" | "worktree_partly_removed" | "worktree_refused" | "write_error";

export type FetchOutcome = "changed" | "unchanged" | "skipped_fresh" | "skipped_busy" | "skipped_operation" | "skipped_backoff" | "failed" | "cancelled" | "timed_out";

export type FetchReport = { readonly outcome: FetchOutcome, readonly remotes: ReadonlyArray<RemoteFetchOutcome>, readonly graph_error: ErrorCode | null, readonly graph_rebuilds: number, };

export type FileAtCommit = { readonly commit: CommitId, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, };

export type FileChange = { readonly commit: CommitId, readonly parents: ReadonlyArray<CommitId>, readonly summary: string, readonly author_name: string, readonly author_email: string, readonly author_timestamp: number, readonly committer_name: string, readonly committer_email: string, readonly committer_timestamp: number, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, } & ({ readonly "kind": "added" } | { readonly "kind": "edited" } | { readonly "kind": "mode_changed" } | { readonly "kind": "deleted" } | { readonly "kind": "renamed" } & CameFrom | { readonly "kind": "copied" } & CameFrom | { readonly "kind": "type_changed" });

export type FileDiff = { 
/**
 * `None` for a file shown whole, which shows no change.
 */
readonly status: Change | null, readonly untracked: boolean, readonly is_binary: boolean, 
/**
 * `None` on a side that holds nothing, and on both sides of a current file.
 */
readonly old_mode: FileMode | null, readonly new_mode: FileMode | null, 
/**
 * `None` on a side that holds no file, and on both sides of a current file's text.
 */
readonly old_size: number | null, readonly new_size: number | null, 
/**
 * `None` where the size is, and on a working-tree side git has not hashed.
 */
readonly old_id: ObjectId | null, readonly new_id: ObjectId | null, 
/**
 * Each a run of lines that `hunks` leave out or hold unchanged.
 */
readonly hidden_whitespace_changes: number, readonly hunks: ReadonlyArray<DiffHunk>, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, readonly old_path: string | null, readonly old_path_bytes?: ReadonlyArray<number>, };

export type FileHistory = { readonly changes: ReadonlyArray<FileChange>, readonly more: boolean, };

export type FileLabelStyle = "filename-first" | "full-path";

export type FileLines = { readonly file_path: string, readonly source: Source, readonly side: Side, readonly start_line: number, readonly end_line: number, };

export type FileMode = "Plain" | "Executable" | "Link" | "Submodule";

export type FileStart = { readonly commit: CommitId, 
/**
 * None where the side shows no commit's file.
 */
readonly change: CommitId | null, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, };

export type FileStat = { readonly insertions: number, readonly deletions: number, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, };

export type FileStatus = { readonly status: Change, 
/**
 * Set only in the working tree's lists, and only while whitespace is ignored.
 */
readonly hidden_whitespace_changes?: number, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, readonly old_path: string | null, readonly old_path_bytes?: ReadonlyArray<number>, };

export type FolderThere = { readonly "kind": "listed", readonly name: string, readonly path: string, readonly repository: boolean, readonly entries: ReadonlyArray<EntryThere>, readonly dropped: number, } | NotAnswered;

export type FollowedLines = { 
/**
 * Numbered from 1, as the commit left the file.
 */
readonly number: number, readonly text: string, readonly written: number, };

export type FontFamily = { readonly name: string, readonly monospace: boolean, };

export type GitPath = string | ReadonlyArray<number>;

export type GraphCommit = { readonly oid: CommitId, readonly short_oid: string, readonly summary: string, readonly body: string | null, readonly author_name: string, readonly author_email: string, readonly author_timestamp: number, readonly parent_oids: ReadonlyArray<CommitId>, readonly column: number, readonly color_index: number, readonly edges: ReadonlyArray<GraphEdge>, readonly refs: ReadonlyArray<RefLabel>, readonly is_head: boolean, readonly is_merge: boolean, readonly is_branch_tip: boolean, readonly is_stash: boolean, readonly in_head_chain: boolean, 
/**
 * `None` when nothing points at the commit that opened this row's lane.
 *
 * Not the nearest ref above the row: a column reused by a later branch, and a tag
 * pointing inside someone else's lane, are both nearer without naming anything.
 */
readonly lane_ref: RefLabel | null, };

export type GraphEdge = { readonly from_column: number, readonly to_column: number, readonly edge_type: EdgeType, readonly color_index: number, readonly dashed: boolean, };

export type GraphResponse = { readonly commits: ReadonlyArray<GraphCommit>, readonly has_more: boolean, readonly max_columns: number, readonly revision: GraphRevision, readonly is_current: boolean, };

export type GraphRevision = number;

export type HeadCommitMessage = { 
/**
 * An amend names it, so that the commit replaced is the one the user was shown, not
 * one that landed meanwhile.
 */
readonly oid: CommitId, readonly message: string, };

export type HistoryPress = { readonly "status": "pressed", readonly steps: ReadonlyArray<ShownStep>, readonly starts: ReadonlyArray<ShownStart>, } | { readonly "status": "refused", readonly reason: OriginRefusal, };

export type HoldRefusal = "mismatched" | "several_holders" | "in_use" | "checked_out" | "rebasing" | "bisecting" | "missing";

export type Integration = { readonly "kind": "up_to_date" } | { readonly "kind": "landed" } | { readonly "kind": "stopped" } & ConflictStop;

export type LineActionOutcome = { 
/**
 * Counts the whitespace and mode changes the view can hide, so the view moves on
 * only from a file that is done.
 */
readonly file_still_changed: boolean, };

export type LineChange = { 
/**
 * None for a merge that changed the lines while joining its parents, and for a
 * binary version, since git prints no lines for either.
 */
readonly lines: FollowedLines | null, readonly commit: CommitId, readonly parents: ReadonlyArray<CommitId>, readonly summary: string, readonly author_name: string, readonly author_email: string, readonly author_timestamp: number, readonly committer_name: string, readonly committer_email: string, readonly committer_timestamp: number, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, } & ({ readonly "kind": "added" } | { readonly "kind": "edited" } | { readonly "kind": "mode_changed" } | { readonly "kind": "deleted" } | { readonly "kind": "renamed" } & CameFrom | { readonly "kind": "copied" } & CameFrom | { readonly "kind": "type_changed" });

export type LineCredits = { readonly "status": "credited", readonly runs: ReadonlyArray<CreditRun>, readonly commits: { readonly [key in CommitId]: BlameCommit }, } | { readonly "status": "refused", readonly reason: OriginRefusal, };

export type LineHistory = { readonly changes: ReadonlyArray<LineChange>, readonly more: boolean, };

export type LinePairing = { readonly "kind": "partner", readonly line: number, } | { readonly "kind": "alone" } | { readonly "kind": "unknown" };

export type LineSpan = { readonly first: number, readonly last: number, };

export type Mac = { readonly name: string, readonly online: boolean, readonly last_seen: string | null, };

export type Macs = { readonly "kind": "no_tailscale" } | { readonly "kind": "off", readonly why: string, } | { readonly "kind": "tagged" } | { readonly "kind": "no_magic_dns" } | { readonly "kind": "listed", readonly macs: ReadonlyArray<Mac>, readonly https: boolean, };

export type MarkConfirmation = { readonly files: ReadonlyArray<ConfirmedFile>, readonly marked: ReadonlyArray<ShownPath>, };

export type MarkdownDiff = { readonly rows: ReadonlyArray<MarkdownRow>, 
/**
 * Whether the sources differ only in what the rendered view cannot show, so
 * every row is unchanged and the frontend explains why nothing is marked.
 */
readonly whitespaceOnly: boolean, 
/**
 * The frontend's row-level hunk fold measures context distance to these lines
 * directly, rather than to a changed row's whole span.
 */
readonly changedLines: ReadonlyArray<number>, readonly beforeLineRewrite?: SourceLineRewrite, readonly afterLineRewrite?: SourceLineRewrite, };

export type MarkdownRow = { readonly "kind": "unchanged", readonly html: Markup, 
/**
 * The block's node kind (`heading`, `paragraph`, `list`, …), so the
 * frontend's heading exception can tell an unchanged heading from an
 * unchanged paragraph without re-parsing the html.
 */
readonly blockKind: string, readonly afterStart: number, readonly afterEnd: number, } | { readonly "kind": "added", readonly html: Markup, readonly afterStart: number, readonly afterEnd: number, } | { readonly "kind": "removed", readonly html: Markup, readonly beforeStart: number, readonly beforeEnd: number, readonly afterAnchor: number, } | { readonly "kind": "changed", readonly beforeHtml: Markup, readonly afterHtml: Markup, readonly beforeSpan: [number, number], 
/**
 * ONE copy of the block carrying both its del and its ins marks, which is
 * what the inline view renders. `None` when no such copy can be built (a
 * dense rewrite, a fence in a quote), and the view falls back to the
 * before/after pair.
 */
readonly mergedHtml?: Markup, 
/**
 * False on every row that has nothing to point at, which must keep the wash or
 * render as two identical copies.
 */
readonly hasTints?: boolean, readonly rendersIdentically?: boolean, 
/**
 * `None` for a block with no leaves and no lines of code, and whenever nothing was dropped, and the
 * frontend then renders `merged_html` in both modes.
 */
readonly hunkMergedHtml?: Markup, readonly hunkBeforeHtml?: Markup, readonly hunkAfterHtml?: Markup, readonly afterStart: number, readonly afterEnd: number, };

export type MatchType = "Sha" | "Message" | "Ref" | "Author";

export type MergeBaseView = { readonly "scope": "empty" } | { readonly "scope": "conflict", readonly "text": string } | { readonly "scope": "file", readonly "text": string };

export type MergeBeginResult = { readonly "kind": "up_to_date" } | { readonly "kind": "fast_forwarded" } | { readonly "kind": "ready", readonly message: string, } | { readonly "kind": "stopped" } & ConflictStop;

export type MergeRegion = { readonly "type": "merged", readonly oursLines: ReadonlyArray<string>, readonly theirsLines: ReadonlyArray<string>, readonly mergedLines: ReadonlyArray<string>, } | { readonly "type": "conflict", readonly oursLines: ReadonlyArray<string>, readonly theirsLines: ReadonlyArray<string>, };

export type MergeSides = { readonly partners?: { readonly [key in number]: ReadonlyArray<number | null> }, readonly ours_spans?: { readonly [key in number]: ReadonlyArray<MergedSpan> }, readonly theirs_spans?: { readonly [key in number]: ReadonlyArray<MergedSpan> }, readonly revision: string, readonly base_oid: ObjectId | null, readonly current_label: string | null, readonly incoming_label: string | null, readonly regions: ReadonlyArray<MergeRegion>, };

export type MergedSpan = { readonly start: number, readonly end: number, readonly syntax_class: string, readonly emphasized: boolean, };

export type NotAnswered = { readonly "kind": "not_connected" } | { readonly "kind": "unavailable" } | { readonly "kind": "unreached", readonly reason: Unreached, readonly why: string, } | { readonly "kind": "failed", readonly why: string, };

export type ObjectId = string & { readonly [kind]: "ObjectId" };

export type Operation = { readonly "kind": "merge", readonly source: string | null, readonly target: string | null, } | { readonly "kind": "rebase", readonly branch: string | null, readonly onto: RebaseOnto | null, 
/**
 * The one a skip leaves out.
 */
readonly commit: OperationCommit | null, readonly progress: RebaseProgress | null, readonly message: string | null, } | { readonly "kind": "cherry_pick", readonly commit: OperationCommit | null, } | { readonly "kind": "revert", readonly commit: OperationCommit | null, } | { readonly "kind": "bisect" } | { readonly "kind": "apply_mailbox" };

export type OperationCommit = { readonly oid: CommitId, readonly summary: string, };

export type OriginRefusal = "binary" | "submodule" | "symlink" | "tooLarge" | "conflicted" | "filterDriver" | "workingTreeEncoding" | "identCleanedDifferently" | "checkoutLinesDiffer";

export type OrphanReason = "CommitGone" | "FileGone" | "LineOutOfRange" | "ContentGone" | "Unreadable";

export type Outcome = { readonly "kind": "landed" } | { readonly "kind": "stopped" } & ConflictStop;

export type Pulled = { readonly outcome: Integration, 
/**
 * Set where the user has to hear of the copy, whichever way the pull ended.
 */
readonly safety_copy: CopyAfterPull | null, readonly fetched: FetchReport | null, };

export type PushTarget = { readonly remote: RemoteName | null, readonly branch: BranchName | null, };

export type Pushed = "something" | "nothing";

export type RebaseOnto = { readonly commit: CommitId, readonly branch: string | null, };

export type RebaseProgress = { readonly step: number, readonly of: number, };

export type RebaseSource = { readonly ref_name: string, readonly tip_oid: CommitId, };

export type RebaseTodo = { readonly source: RebaseSource, readonly base_oid: CommitId | null, readonly base_branch: string | null, readonly items: ReadonlyArray<RebaseTodoItem>, };

export type RebaseTodoItem = { readonly oid: CommitId, readonly short_oid: string, readonly summary: string, readonly message: string, readonly author_name: string, readonly author_timestamp: number, };

export type Recent = { readonly "kind": "sharing", readonly repositories: ReadonlyArray<RepositoryThere>, readonly dropped: number, } | NotAnswered;

export type RefLabel = { readonly name: string, readonly short_name: string, readonly ref_type: RefType, readonly is_head: boolean, readonly color_index: number, };

export type RefType = "DetachedHead" | "LocalBranch" | "RemoteBranch" | "Tag" | "Stash";

export type RefsResponse = { 
/**
 * Set before the branch has a commit too, while `local` does not hold it.
 */
readonly head_branch: BranchName | null, readonly detached_head: CommitId | null, readonly local: ReadonlyArray<BranchInfo>, readonly remote: ReadonlyArray<RemoteBranchInfo>, readonly tags: ReadonlyArray<RefLabel>, readonly stashes: ReadonlyArray<StashEntry>, };

export type RemoteBranchInfo = { readonly name: string, readonly remote: string | null, readonly name_in_remote: string, };

export type RemoteFetchOutcome = { readonly remote: RemoteName, readonly outcome: FetchOutcome, readonly last_attempt_ms: number | null, readonly last_success_ms: number | null, readonly retry_at_ms: number | null, readonly error_code: ErrorCode | null, readonly error_message: string | null, };

export type RemoteName = string & { readonly [kind]: "RemoteName" };

export type RemovalRisk = { readonly "kind": "changes" } | { readonly "kind": "unchecked" } | { readonly "kind": "locked", readonly reason: string | null, } | { readonly "kind": "submodules" };

export type Reply = { readonly id: ReplyId, readonly text: string, readonly text_html: Markup, readonly channel: Channel, readonly created_at: number, readonly pending: boolean, readonly seen: boolean, };

export type ReplyId = string & { readonly [kind]: "ReplyId" };

export type RepositoryReviews = { readonly reviews: ReadonlyArray<Review>, readonly active: ReviewContents | null, readonly snapshots: ReviewSnapshots, };

export type RepositoryThere = { readonly name: string, readonly path: string, };

export type RevertBeginResult = { readonly "kind": "ready", readonly message: string | null, } | { readonly "kind": "stopped" } & ConflictStop;

export type Review = { readonly id: ReviewId, readonly title: string, readonly state: ReviewState, readonly visible_to_agent: boolean, readonly archived: boolean, readonly thread_count: number, readonly unresolved_count: number, readonly pending_count: number, readonly created_at: number, };

export type ReviewCommit = { readonly oid: CommitId, readonly short_oid: string, readonly summary: string, readonly is_snapshot: boolean, readonly lane_ref: RefLabel | null, readonly color_index: number | null, readonly author_timestamp: number | null, readonly exists: boolean, readonly picked: boolean, };

export type ReviewContents = { readonly review_id: ReviewId, readonly threads: ReadonlyArray<Thread>, readonly commits: ReadonlyArray<ReviewCommit>, };

export type ReviewId = string & { readonly [kind]: "ReviewId" };

export type ReviewSnapshots = { readonly working_tree_snapshot: CommitId | null, readonly index_snapshot: CommitId | null, };

export type ReviewState = "open" | "stale" | "settled";

export type SearchResult = { readonly oid: CommitId, readonly match_types: ReadonlyArray<MatchType>, };

export type SharingKind = { readonly "kind": "other-system" } | { readonly "kind": "unavailable", readonly reasons: ReadonlyArray<string>, } | { readonly "kind": "blocked-by-mapping", readonly port: number, readonly mapping: string, } | { readonly "kind": "blocked-by-squatter", readonly squatter: string, } | { readonly "kind": "turned-off-in-login-items" } | { readonly "kind": "off" } | { readonly "kind": "on" } | { readonly "kind": "on-not-answering", readonly stopped: string, } | { readonly "kind": "partly-on" };

export type SharingMachine = { readonly name: string, };

export type SharingState = { readonly sharing: SharingKind, readonly canTurnOn: boolean, readonly canTurnOff: boolean, readonly machine: SharingMachine | null, readonly cutAfterSeconds: number, };

export type SharingTurnedOff = { readonly state: SharingState, readonly left: ReadonlyArray<string>, };

export type ShownPath = { readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, };

export type ShownStart = { readonly commit: CommitId, readonly lines: LineSpan | null, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, };

export type ShownStep = { readonly change: UncommittedChangeKind, };

export type Side = "Old" | "New";

export type Source = "Diff" | "FullFile";

export type SourceLineRewrite = { readonly "kind": "frontMatter", readonly sourceLines: number, readonly renderedLines: number, } | { readonly "kind": "unsupported" };

export type StashEntry = { readonly index: number, readonly name: string, readonly short_name: string, readonly oid: CommitId, readonly parent_oid: CommitId | null, };

export type StateChange = { readonly state: ThreadState, readonly channel: Channel, readonly commit: CommitId | null, readonly created_at: number, };

export type StoppedOperation = "merge" | "rebase" | "cherry_pick" | "revert" | "stash";

export type TabSession = { readonly writer: number, readonly tabs: unknown, readonly tabGroups: unknown, readonly activeTabId: unknown, };

export type Thread = { readonly id: ThreadId, readonly review_id: ReviewId, readonly text: string, readonly anchor: Anchor | null, readonly cached_excerpt: string | null, readonly commit_oid: CommitId | null, readonly content_pin: ContentPin | null, 
/**
 * The frontend renders at this line and performs no occurrence search of its own, so
 * the two sides cannot disagree about what an occurrence is.
 */
readonly resolved_start_line: number | null, readonly state: ThreadState, readonly stale: boolean, readonly channel: Channel, readonly pending: boolean, readonly whole_file: boolean, readonly batch_held: boolean, readonly allowed_transitions: ReadonlyArray<ThreadState>, readonly text_html: Markup, readonly folded_text: string, 
/**
 * In the UTF-16 offsets the card slices by, over the line's code past the gutter a
 * diff excerpt carries. Empty when there is no excerpt.
 */
readonly excerpt_spans: ReadonlyArray<ReadonlyArray<MergedSpan>>, readonly replies: ReadonlyArray<Reply>, readonly history: ReadonlyArray<StateChange>, readonly follows: ReadonlyArray<ThreadFollow>, 
/**
 * Wall-clock seconds.
 */
readonly created_at: number, };

export type ThreadFollow = { readonly from: CommitId, readonly to: CommitId, readonly created_at: number, };

export type ThreadId = string & { readonly [kind]: "ThreadId" };

export type ThreadState = "open" | "addressed" | "done" | "dismissed";

export type TrackedFile = { readonly changed: boolean, readonly path: string, 
/**
 * Set only when the shown path escapes some of its bytes.
 */
readonly path_bytes?: ReadonlyArray<number>, };

export type UncommittedChangeKind = "staged" | "unstaged" | "untracked" | "stashed" | "snapshot";

export type UndoResult = { 
/**
 * A redo restores the undone commit onto this position and nowhere else, since after a
 * checkout, a reset or a new commit it would move the branch off that history.
 */
readonly head_oid: CommitId, readonly undone_oid: CommitId, readonly next_to_undo: CommitToUndo | null, };

export type Unreached = "not_sharing" | "no_answer" | "other_version" | "full" | "busy" | "not_serving" | "broken_sharing" | "other";

export type UpdatePermit = string & { readonly [kind]: "UpdatePermit" };

export type UpdatePhase = "manual" | "idle" | "checking" | "available" | "downloading" | "ready" | "preparing" | "installing" | "recovery";

export type UpdateStatus = { readonly phase: UpdatePhase, readonly current_version: string, readonly version: string | null, readonly notes: string | null, readonly message: string | null, readonly downloaded: number, readonly total: number | null, readonly eligible: boolean, };

export type WorkingTreeStatus = { readonly unstaged: ReadonlyArray<FileStatus>, readonly staged: ReadonlyArray<FileStatus>, readonly conflicted: ReadonlyArray<FileStatus>, };

export const THREAD_STATES: readonly ThreadState[] = ["open","addressed","done","dismissed"];

export const SETTLED_THREAD_STATES: readonly ThreadState[] = ["done","dismissed"];

export interface CommandReplies {
	readonly add_commit_thread: void;
	readonly add_current_file_thread: void;
	readonly add_reply: void;
	readonly add_review_commit: void;
	readonly add_thread: void;
	readonly amend_commit: void;
	readonly archive_review: void;
	readonly blame_settings: BlameSettingsVersion;
	readonly branch_hold: BranchHold;
	readonly can_take_sides: boolean;
	readonly cancel_remote_op: void;
	readonly canonical_repo_path: string;
	readonly checkout_branch: void;
	readonly checkout_commit: void;
	readonly checkout_remote_branch: BranchName;
	readonly cherry_pick: Outcome;
	readonly cherry_pick_abort: void;
	readonly cherry_pick_continue: Conclusion;
	readonly close_repo: void;
	readonly commit_stat: ReadonlyArray<FileStat>;
	readonly commit_to_undo: CommitToUndo | null;
	readonly commits_left_behind: number;
	readonly commits_only_on_branch: number;
	readonly compare_stat: ReadonlyArray<FileStat>;
	readonly create_branch: void;
	readonly create_commit: void;
	readonly create_review: ReviewId;
	readonly create_tag: void;
	readonly delete_branch: DeletedBranch;
	readonly delete_draft: void;
	readonly delete_remote_branch: void;
	readonly delete_remote_tag: void;
	readonly delete_reply: void;
	readonly delete_review: void;
	readonly delete_tag: void;
	readonly delete_thread: void;
	readonly diff_commit_file: FileDiff | null;
	readonly diff_compare_file: FileDiff | null;
	readonly diff_staged: FileDiff | null;
	readonly diff_unstaged: FileDiff | null;
	readonly discard_all: void;
	readonly discard_file: void;
	readonly discard_files: void;
	readonly discard_hunk: LineActionOutcome;
	readonly discard_lines: LineActionOutcome;
	readonly edit_reply: void;
	readonly edit_thread: void;
	readonly enclosing_repository: string | null;
	readonly ensure_review_snapshot: CommitId;
	readonly fast_forward_to: void;
	readonly file_history: FileHistory;
	readonly file_history_starts: ReadonlyArray<FileStart>;
	readonly file_version: FileDiff | null;
	readonly force_close_repo: void;
	readonly generate_review_doc: string;
	readonly get_commit_detail: CommitDetail;
	readonly get_commit_graph: GraphResponse | null;
	readonly get_commit_stats: { readonly [key in CommitId]: DiffStat };
	readonly get_draft: Draft | null;
	readonly get_file_label_style: FileLabelStyle;
	readonly get_graph_prefix: GraphResponse;
	readonly get_head_commit_message: HeadCommitMessage;
	readonly get_merge_base: MergeBaseView;
	readonly get_merge_message: string | null;
	readonly get_merge_sides: MergeSides;
	readonly get_operation_state: Operation | null;
	readonly get_push_target: PushTarget;
	readonly get_rebase_todo: RebaseTodo;
	readonly get_status: WorkingTreeStatus;
	readonly get_user_name: string | null;
	readonly get_wip_diff_stats: DiffStat;
	readonly git_fetch: FetchReport | null;
	readonly git_fetch_background: FetchReport;
	readonly git_pull: Pulled;
	readonly git_push: Pushed;
	readonly git_push_force: void;
	readonly git_push_publish: void;
	readonly head_oid: CommitId | null;
	readonly highlight_merge_output: { readonly [key in number]: ReadonlyArray<MergedSpan> } | null;
	readonly history_press: HistoryPress;
	readonly is_worktree_dirty: boolean;
	readonly line_credits: LineCredits;
	readonly line_history: LineHistory;
	readonly list_commit_files: ReadonlyArray<FileStatus>;
	readonly list_compare_files: ReadonlyArray<FileStatus>;
	readonly list_fonts: ReadonlyArray<FontFamily>;
	readonly list_macs: Macs;
	readonly list_refs: RefsResponse;
	readonly list_remotes: ReadonlyArray<RemoteName>;
	readonly list_stashes: ReadonlyArray<StashEntry>;
	readonly list_tracked_files: ReadonlyArray<TrackedFile>;
	readonly machine_folder: FolderThere;
	readonly machine_recent_repositories: Recent;
	readonly mark_conflicts_resolved: void;
	readonly mark_replies_seen: number;
	readonly merge_abort: void;
	readonly merge_branch_begin: MergeBeginResult;
	readonly merge_continue: void;
	readonly open_current_file: FileDiff;
	readonly open_repo: void;
	readonly perf_append: void;
	readonly perf_reset: string;
	readonly prefs_get: unknown;
	readonly prefs_open_tabs: TabSession;
	readonly prefs_set: void;
	readonly prefs_set_tabs: void;
	readonly prepare_mark_resolved: MarkConfirmation;
	readonly publish_branch: void;
	readonly push_branch: Pushed;
	readonly push_tag: Pushed;
	readonly read_review: ReviewContents;
	readonly read_reviews: RepositoryReviews;
	readonly rebase_abort: void;
	readonly rebase_branch: Integration;
	readonly rebase_continue: Outcome;
	readonly rebase_skip: Outcome;
	readonly reconnect_machine: void;
	readonly redo_branch_delete: DeletedBranch;
	readonly redo_commit: void;
	readonly refresh_commit_graph: GraphResponse | null;
	readonly refresh_thread_ref_staleness: number;
	readonly refresh_thread_staleness: number;
	readonly remove_review_commit: void;
	readonly rename_branch: void;
	readonly rename_review: void;
	readonly render_comment_preview: Markup;
	readonly render_markdown_diff: MarkdownDiff;
	readonly reset_to_commit: void;
	readonly resolve_commit_hashes: { readonly [key in string]: CommitId };
	readonly resolve_ref: CommitId;
	readonly resolve_thread_refs: ReadonlyArray<CommentResolution>;
	readonly resolve_threads: ReadonlyArray<CommentResolution>;
	readonly restore_branch: void;
	readonly revert_abort: void;
	readonly revert_commit_begin: RevertBeginResult;
	readonly revert_continue: Conclusion;
	readonly save_draft: void;
	readonly save_merge_result: void;
	readonly search_commits: ReadonlyArray<SearchResult>;
	readonly seed_review_range: void;
	readonly send_review: void;
	readonly set_active_review: void;
	readonly set_ref_visibility: GraphResponse;
	readonly set_thread_state: void;
	readonly set_traffic_light_zoom: void;
	readonly sharing_open_login_items: void;
	readonly sharing_state: SharingState;
	readonly sharing_turn_off: SharingTurnedOff;
	readonly sharing_turn_on: SharingState;
	readonly stage_all: void;
	readonly stage_file: void;
	readonly stage_files: void;
	readonly stage_hunk: LineActionOutcome;
	readonly stage_lines: LineActionOutcome;
	readonly start_interactive_rebase: Outcome;
	readonly stash_apply: Outcome;
	readonly stash_drop: void;
	readonly stash_pop: Outcome;
	readonly stash_save: void;
	readonly unarchive_review: void;
	readonly undo_commit: UndoResult;
	readonly unstage_all: void;
	readonly unstage_file: void;
	readonly unstage_files: void;
	readonly unstage_hunk: LineActionOutcome;
	readonly unstage_lines: LineActionOutcome;
	readonly updates_abort: UpdateStatus;
	readonly updates_cancel: UpdateStatus;
	readonly updates_check: UpdateStatus;
	readonly updates_download: UpdateStatus;
	readonly updates_drained: void;
	readonly updates_install: void;
	readonly updates_prepare: UpdatePermit;
	readonly updates_ready: UpdateStatus;
	readonly updates_resume: void;
	readonly updates_status: UpdateStatus;
}
