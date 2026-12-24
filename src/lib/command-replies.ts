// Written by `just command-types` from the Rust types the commands answer with. Change
// the Rust type and run it again.

import type { Markup } from "./markup.js";

/** What sets one kind of text apart from another, so that a thread's id cannot stand in
 *  for its review's. No value in the window holds it. */
declare const kind: unique symbol;

export type Anchor = { commit_oid: string, file_path: string, source: Source, side: Side, start_line: number, end_line: number, };

export type BlameCommit = { summary: string, author_name: string, author_email: string, author_timestamp: number, committer_name: string, committer_email: string, committer_timestamp: number, 
/**
 * History stops at this commit, as at a shallow clone's edge, so the lines may be
 * older than it.
 */
boundary: boolean, };

export type BranchHold = { "kind": "not_held" } | { "kind": "offer", name: string, path: string, } | { "kind": "warn", name: string, path: string, reasons: Array<RemovalRisk>, } | { "kind": "refuse", paths: Array<string>, reason: HoldRefusal, };

export type BranchInfo = { name: BranchName, is_head: boolean, upstream: string | null, ahead: number, behind: number, last_commit_timestamp: number, };

export type BranchName = string & { readonly [kind]: "BranchName" };

export type CameFrom = { old_path: string, old_path_bytes?: Array<number>, 
/**
 * Whether the file's text changed in the same commit.
 */
edited: boolean, };

export type Channel = "human" | "agent";

export type CommandError = { code: ErrorCode, message: string, 
/**
 * The message of the pull safety copy the failed pull kept in the stash list.
 */
pull_safety_copy?: string, 
/**
 * Why the pull ran without a pull safety copy of changes it had to guard.
 */
pull_safety_copy_refused?: string, working_revision?: string, };

export type CommentResolution = { id: ThreadId, resolvable: boolean, reason: OrphanReason | null, };

export type CommitDetail = { oid: string, short_oid: string, summary: string, body: string | null, 
/**
 * The whole message as written, which `summary` and `body` reshape for display.
 */
message: string, author_name: string, author_email: string, author_timestamp: number, committer_name: string, committer_email: string, committer_timestamp: number, parent_oids: Array<string>, 
/**
 * The commit is a stash entry, whose own commits record who stashed the changes
 * and when rather than who wrote them.
 */
is_stash: boolean, };

export type CommitId = string;

export type CommittedLines = { commit: CommitId, source_path: string, source_path_bytes?: Array<number>, source_line: number, credit: Credit, 
/**
 * The file as it stood in the parent the commit changed it from.
 */
before?: FileAtCommit, };

export type Conclusion = "committed" | "skipped" | "needs_message";

export type ConfirmedFile = { path: string, revision: string, };

export type ContentPin = { file_path: string, block: string, ordinal: number, start_line: number, end_line: number, };

export type Credit = "changed" | "passed_over_ignored" | "unblamable";

export type CreditRun = { 
/**
 * The run's first line in the shown file, numbered from 1.
 */
line: number, count: number, } & ({ "kind": "committed" } & CommittedLines | { "kind": "uncommitted", change: UncommittedChangeKind, });

export type DeletedBranch = { deletion: number, name: BranchName, tip: CommitId, 
/**
 * Where HEAD was when the branch went, or None on an unborn HEAD. Undo takes the
 * delete back before a commit only while HEAD is still here.
 */
head_oid: CommitId | null, };

export type DiffHunk = { header: string, old_start: number, old_lines: number, new_start: number, new_lines: number, 
/**
 * Present on the staged and unstaged hunks the user can act on.
 */
fingerprint?: string, lines: Array<DiffLine>, };

export type DiffLine = { origin: DiffOrigin, content: string, old_lineno: number | null, new_lineno: number | null, 
/**
 * Offsets in UTF-16 code units, not bytes: the frontend renders with
 * `content.slice(start, end)`, so `merged_spans_to_utf16` converts at the
 * enrich boundary. Rust-side span math elsewhere stays byte-based.
 */
spans: Array<MergedSpan>, pairing: LinePairing, };

export type DiffOrigin = "Context" | "Add" | "Delete" | "NoNewline";

export type DiffRow = { "kind": "unchanged", html: Markup, 
/**
 * The block's node kind (`heading`, `paragraph`, `list`, …), so the
 * frontend's heading exception can tell an unchanged heading from an
 * unchanged paragraph without re-parsing the html. Named `block_kind`,
 * never `kind`, because `kind` is `DiffRow`'s own serde tag.
 */
blockKind: string, afterStart: number, afterEnd: number, } | { "kind": "added", html: Markup, afterStart: number, afterEnd: number, } | { "kind": "removed", html: Markup, beforeStart: number, beforeEnd: number, afterAnchor: number, } | { "kind": "changed", beforeHtml: Markup, afterHtml: Markup, beforeSpan: [number, number], 
/**
 * ONE copy of the block carrying both its del and its ins marks, which is
 * what the inline view renders. `None` when no such copy can be built (a
 * code block, a dense rewrite), and the view falls back to the
 * before/after pair.
 */
mergedHtml?: Markup, 
/**
 * Whether the fragments already point at what changed, so the frontend
 * can drop the block-level wash and let the tinted leaf carry the
 * highlight alone. False on every row that has nothing to point at, which
 * must keep the wash or render as two identical copies.
 */
hasTints?: boolean, 
/**
 * Whether the two sides render to the same visible text. A rewrap
 * changes the source lines but not one rendered word, so the row is
 * `Changed` with nothing to tint, and the frontend says so instead of
 * showing an unexplained block.
 */
rendersIdentically?: boolean, 
/**
 * The hunk-mode copy of a changed container: `merged_html` with every
 * run of unchanged leaves outside the context window removed. `None` for
 * a block with no leaves, and whenever nothing was dropped, and the
 * frontend then renders `merged_html` in both modes.
 */
hunkMergedHtml?: Markup, 
/**
 * The same fold applied to the two split-column fragments. Absent
 * under the same conditions as `hunk_merged_html`.
 */
hunkBeforeHtml?: Markup, hunkAfterHtml?: Markup, afterStart: number, afterEnd: number, };

export type DiffStat = { insertions: number, deletions: number, files_changed: number, };

export type DiffStatus = "Added" | "Deleted" | "Modified" | "Renamed" | "Untracked" | "Typechange" | "Conflicted" | "Unknown";

export type DirtyCounts = { staged: number, unstaged: number, conflicted: number, modified: number, new: number, deleted: number, renamed: number, typechange: number, };

export type Draft = { text: string, anchor: Anchor | null, whole_file: boolean, };

export type EdgeType = "Straight" | "MergeLeft" | "MergeRight" | "ForkLeft" | "ForkRight";

export type EntryThere = { 
/**
 * The subfolder as the window names it, `tailnet://<machine><path>`.
 */
name: string, 
/**
 * Its path on its machine.
 */
path: string, 
/**
 * Whether it is a repository.
 */
repository: boolean, 
/**
 * Whether Finder hides it there.
 */
hidden: boolean, 
/**
 * When it last changed, in seconds since the Unix epoch.
 */
modified: number, };

export type ErrorCode = "ambiguous_id" | "amend_stale" | "app_data_dir" | "archived" | "auth_failure" | "autostash_conflict" | "bad_path" | "bad_range" | "bad_request" | "bad_uri" | "bare_repo" | "base_unavailable" | "binary_conflict" | "blame_error" | "blame_ignore_list" | "blame_output" | "blame_rev" | "blame_timeout" | "branch_exists" | "branch_in_worktree" | "branch_not_deleted" | "cancelled" | "cannot_delete_head" | "cannot_separate_changes" | "cherry_pick_empty" | "cherry_pick_error" | "commit_error" | "conflict_changed" | "conflict_in_progress" | "conflict_state" | "conflicted_index" | "connection_ended" | "converted_by_git" | "data_dir_disagreement" | "delete_conflict" | "dirty_workdir" | "fetch_destination_checked_out" | "fetch_head_error" | "fetch_invalid_destination" | "fetch_metadata" | "fetch_mid_operation" | "fetch_tag_conflict" | "file_conflicted" | "file_history_error" | "file_history_output" | "file_history_timeout" | "file_not_found" | "fork_point_error" | "git_ambiguous" | "git_applied" | "git_apply_fail" | "git_auth" | "git_bare_repo" | "git_buf_size" | "git_certificate" | "git_conflict" | "git_directory" | "git_eof" | "git_error" | "git_exists" | "git_hashsum_mismatch" | "git_index_dirty" | "git_invalid" | "git_invalid_spec" | "git_locked" | "git_merge_conflict" | "git_modified" | "git_not_fast_forward" | "git_not_found" | "git_owner" | "git_peel" | "git_timeout" | "git_unborn_branch" | "git_uncommitted" | "git_unmerged" | "git_user" | "graph_changed" | "graph_metadata" | "illegal_transition" | "index_conflict" | "invalid_args" | "invalid_branch_name" | "invalid_oid" | "invalid_path" | "invalid_range" | "invalid_ref" | "invalid_rev" | "io_error" | "json" | "line_apply_failed" | "link_conflict" | "listener_not_answering" | "listener_not_stopped" | "machine_misanswered" | "machine_not_connected" | "machine_refused" | "machine_stopped_partway" | "machine_unreachable" | "machines_unavailable" | "merge_commit" | "merge_conflict" | "merge_error" | "merge_recovery" | "merge_recovery_volume" | "missing_file" | "needs_newer_git" | "no_conflict_regions" | "no_data_dir" | "no_fetch_refspec" | "no_home" | "no_program" | "no_push_target" | "no_threads" | "no_upstream" | "no_workdir" | "non_fast_forward" | "not_a_blob" | "not_a_git_repo" | "not_a_remote_branch" | "not_conflicted" | "not_downloaded" | "not_editable" | "not_fast_forward" | "not_found" | "not_open" | "nothing_to_stash" | "nothing_to_undo" | "op_in_progress" | "op_in_progress_local" | "patch_parse_failed" | "path_escape" | "pull_kept_copy" | "pull_without_copy" | "push_declined" | "push_lease_refused" | "push_target_changed" | "read_error" | "rebase_conflict" | "rebase_error" | "rebase_has_merge" | "rebase_todo_stale" | "redo_error" | "redo_missing" | "redo_stale" | "relative_folder" | "remote_error" | "reset_error" | "restore_missing" | "revert_empty" | "revert_error" | "samples" | "serialize" | "settings_not_opened" | "settings_unsupported" | "sharing_not_mapped" | "sharing_refused" | "sharing_unanswered" | "spawn_error" | "stage_failed" | "staged_changes" | "stale_hunk" | "stash_incomplete" | "stash_not_found" | "stash_overlaps_staged" | "stash_overwrites_changes" | "store" | "store_corrupt" | "store_incomplete" | "store_locked" | "store_newer" | "tab_session_replaced" | "tag_exists" | "timed_out" | "too_many_hashes" | "unborn_branch" | "unclosed_conflict" | "undo_error" | "undo_stale" | "unreadable_folder" | "unrelated_history" | "unresolved_conflicts" | "unsupported" | "unsupported_transport" | "update_active" | "update_busy" | "update_cancelled" | "update_not_enabled" | "update_permit_invalid" | "update_record" | "update_recovery" | "update_saved_data" | "update_stale" | "update_undelivered" | "update_unsupported" | "update_untrusted" | "update_window_state" | "version_changed" | "watch" | "worker_failed" | "worker_input" | "worker_output" | "worker_protocol" | "worker_request" | "worker_setup" | "worker_unavailable" | "worker_wait" | "worktree_at_risk" | "worktree_changed" | "worktree_not_removed" | "worktree_partly_removed" | "worktree_refused" | "write_error";

export type FetchOutcome = "changed" | "unchanged" | "skipped_fresh" | "skipped_busy" | "skipped_operation" | "skipped_backoff" | "failed" | "unsupported" | "cancelled" | "timed_out";

export type FetchReport = { outcome: FetchOutcome, remotes: Array<RemoteFetchOutcome>, graph_error: ErrorCode | null, graph_rebuilds: number, };

export type FileAtCommit = { commit: CommitId, path: string, path_bytes?: Array<number>, };

export type FileChange = { commit: CommitId, parents: Array<CommitId>, summary: string, author_name: string, author_email: string, author_timestamp: number, committer_name: string, committer_email: string, committer_timestamp: number, 
/**
 * The file's path after the change, or the path a deletion removed.
 */
path: string, path_bytes?: Array<number>, } & ({ "kind": "added" } | { "kind": "edited" } | { "kind": "mode_changed" } | { "kind": "deleted" } | { "kind": "renamed" } & CameFrom | { "kind": "copied" } & CameFrom | { "kind": "type_changed" });

export type FileDiff = { path: string, old_path: string | null, 
/**
 * Populated only when a displayed name needs byte escapes.
 */
path_bytes?: Array<number>, old_path_bytes?: Array<number>, status: DiffStatus, is_binary: boolean, 
/**
 * The file's size in bytes on each side. `None` on a side where the file
 * does not exist, so an added file has no `old_size`, and on both sides of
 * a commit's file list, which reads no content.
 */
old_size: number | null, new_size: number | null, 
/**
 * The git blob id of the file's content on each side, so a reader can tell
 * two versions apart without their bytes. `None` where the size is, and on
 * a working-tree side libgit2 has not hashed.
 */
old_id: string | null, new_id: string | null, hunks: Array<DiffHunk>, };

export type FileHistory = { changes: Array<FileChange>, 
/**
 * Older changes stand behind the last one, for a later page to read.
 */
more: boolean, };

export type FileLabelStyle = "filename-first" | "full-path";

export type FileStart = { commit: CommitId, path: string, 
/**
 * The path as git holds it, where it is not UTF-8.
 */
path_bytes?: Array<number>, 
/**
 * The change of that history the shown commit made, or the newest one below a
 * commit that left the file alone. None where the side shows no commit's file.
 */
change: CommitId | null, };

export type FileStatus = { path: string, old_path: string | null, path_bytes?: Array<number>, old_path_bytes?: Array<number>, status: FileStatusType, is_binary: boolean, can_take_sides?: boolean, };

export type FileStatusType = "New" | "Modified" | "Deleted" | "Renamed" | "Typechange" | "Conflicted";

export type FolderThere = { "kind": "listed", name: string, path: string, repository: boolean, entries: Array<EntryThere>, dropped: number, } | { "kind": "not_connected" } | { "kind": "unavailable" } | { "kind": "unreached", reason: Unreached, why: string, } | { "kind": "failed", why: string, };

export type FontFamily = { name: string, 
/**
 * Whether its letters and digits are all the same width.
 */
monospace: boolean, };

export type GraphCommit = { oid: string, short_oid: string, summary: string, body: string | null, author_name: string, author_email: string, author_timestamp: number, parent_oids: Array<string>, column: number, color_index: number, edges: Array<GraphEdge>, refs: Array<RefLabel>, is_head: boolean, is_merge: boolean, is_branch_tip: boolean, is_stash: boolean, in_head_chain: boolean, 
/**
 * The ref on the commit that opened this row's lane, which names the line of history
 * the row belongs to. `None` when nothing points at that commit.
 *
 * Not the nearest ref above the row: a column reused by a later branch, and a tag
 * pointing inside someone else's lane, are both nearer without naming anything. A lane
 * only a tag holds is named by that tag.
 */
lane_ref: RefLabel | null, };

export type GraphEdge = { from_column: number, to_column: number, edge_type: EdgeType, color_index: number, dashed: boolean, };

export type GraphResponse = { commits: Array<GraphCommit>, 
/**
 * Whether the graph holds rows below `commits`.
 */
has_more: boolean, max_columns: number, revision: number, 
/**
 * False when the graph may predate a change the watcher reported, which a
 * refresh brings in.
 */
checked: boolean, };

export type HeadCommitMessage = { 
/**
 * The commit the message belongs to. An amend names it, so that the commit
 * replaced is the one the user was shown, not one that landed meanwhile.
 */
oid: string, subject: string, body: string | null, };

export type HistoryPress = { "status": "pressed", steps: Array<ShownStep>, starts: Array<ShownStart>, } | { "status": "refused", reason: OriginRefusal, };

export type HoldRefusal = "mismatched" | "several_holders" | "open_in_tab" | "checked_out" | "rebasing" | "bisecting" | "missing";

export type LineActionOutcome = { 
/**
 * Whether the file still differs on that side, counting the whitespace and mode
 * changes the view can hide, so the view moves on only from a file that is done.
 */
file_still_changed: boolean, };

export type LineChange = { 
/**
 * The followed lines as the commit left them, a run for each range git followed,
 * in the file's order. None for a merge that changed them while joining its
 * parents, for which git prints no patch.
 */
ranges: Array<LineRange>, commit: CommitId, parents: Array<CommitId>, summary: string, author_name: string, author_email: string, author_timestamp: number, committer_name: string, committer_email: string, committer_timestamp: number, 
/**
 * The file's path after the change, or the path a deletion removed.
 */
path: string, path_bytes?: Array<number>, } & ({ "kind": "added" } | { "kind": "edited" } | { "kind": "mode_changed" } | { "kind": "deleted" } | { "kind": "renamed" } & CameFrom | { "kind": "copied" } & CameFrom | { "kind": "type_changed" });

export type LineCredits = { "status": "credited", runs: Array<CreditRun>, 
/**
 * Each commit a run credits.
 */
commits: { [key in CommitId]: BlameCommit }, } | { "status": "refused", reason: OriginRefusal, };

export type LineHistory = { changes: Array<LineChange>, 
/**
 * Older changes stand behind the last one, for a later page to read.
 */
more: boolean, };

export type LinePairing = { "kind": "partner", line: number, } | { "kind": "alone" } | { "kind": "unknown" };

export type LineRange = { 
/**
 * The number of the run's first line, from 1.
 */
start: number, lines: Array<RangeLine>, };

export type LineSpan = { first: number, last: number, };

export type Mac = { 
/**
 * Its short name, the one a tab and the dial use.
 */
name: string, 
/**
 * Whether the tailnet holds it connected now.
 */
online: boolean, 
/**
 * When the tailnet last saw it connected, as Tailscale writes the time, for a Mac
 * that is offline.
 */
last_seen: string | null, };

export type Macs = { "kind": "no_tailscale" } | { "kind": "off", why: string, } | { "kind": "tagged" } | { "kind": "no_magic_dns" } | { "kind": "listed", macs: Array<Mac>, https: boolean, };

export type MarkConfirmation = { files: Array<ConfirmedFile>, marked: Array<string>, };

export type MarkdownDiff = { rows: Array<DiffRow>, 
/**
 * Whether the sources differ only in what the rendered view cannot show, so
 * every row is unchanged and the frontend explains why nothing is marked.
 */
whitespaceOnly: boolean, 
/**
 * The after side's changed source lines, in order. The frontend's
 * row-level hunk fold measures context distance to these lines directly,
 * rather than to a changed row's whole span.
 */
changedLines: Array<number>, beforeLineRewrite?: SourceLineRewrite, afterLineRewrite?: SourceLineRewrite, };

export type MatchType = "Sha" | "Message" | "Ref" | "Author";

export type MergeBaseView = { "scope": "empty" } | { "scope": "conflict", "text": string } | { "scope": "file", "text": string };

export type MergeBeginResult = { "kind": "fast_forwarded" } | { "kind": "conflicts" } | { "kind": "ready", message: string, };

export type MergeRegion = { "type": "merged", oursLines: Array<string>, theirsLines: Array<string>, mergedLines: Array<string>, } | { "type": "conflict", oursLines: Array<string>, theirsLines: Array<string>, };

export type MergeSides = { revision: string, base_oid: string | null, current_label: string | null, incoming_label: string | null, regions: Array<MergeRegion>, conflict_partners?: { [key in number]: Array<number | null> }, ours_spans?: { [key in number]: Array<MergedSpan> }, theirs_spans?: { [key in number]: Array<MergedSpan> }, };

export type MergedSpan = { start: number, end: number, syntax_class: string, emphasized: boolean, };

export type OperationCommit = { oid: string, summary: string, };

export type OperationInfo = { op_type: OperationType, source_branch: string | null, target_branch: string | null, 
/**
 * The full oid a rebase replays onto, whether or not a branch names it.
 */
onto_oid: string | null, progress: string | null, rebase_message: string | null, 
/**
 * The commit a cherry-pick applies or a revert undoes. None for a merge or a rebase.
 */
commit: OperationCommit | null, };

export type OperationType = "None" | "Merge" | "Rebase" | "CherryPick" | "Revert";

export type OriginRefusal = "binary" | "submodule" | "symlink" | "pathNotUtf8" | "tooLarge" | "conflicted" | "filterDriver" | "workingTreeEncoding" | "identCleanedDifferently" | "checkoutLinesDiffer";

export type OrphanReason = "CommitGone" | "FileGone" | "LineOutOfRange" | "ContentGone" | "Unreadable";

export type PushTarget = { remote: RemoteName | null, branch: BranchName | null, };

export type RangeLine = { text: string, 
/**
 * The commit wrote this line, where it left the others as they were.
 */
changed: boolean, };

export type RebaseSource = { ref_name: string, tip_oid: CommitId, };

export type RebaseStartResult = { "kind": "completed" } | { "kind": "stopped" };

export type RebaseTodo = { source: RebaseSource, base_oid: string | null, 
/**
 * The branch pointing to the resolved base, when there is a plan to show.
 */
base_branch: string | null, items: Array<RebaseTodoItem>, };

export type RebaseTodoItem = { oid: string, short_oid: string, summary: string, author_name: string, author_timestamp: number, };

export type Recent = { "kind": "sharing", repositories: Array<RepositoryThere>, dropped: number, } | { "kind": "not_connected" } | { "kind": "unavailable" } | { "kind": "unreached", reason: Unreached, why: string, } | { "kind": "failed", why: string, };

export type RefLabel = { name: string, short_name: string, ref_type: RefType, is_head: boolean, color_index: number, };

export type RefType = "LocalBranch" | "RemoteBranch" | "Tag" | "Stash";

export type RefsResponse = { local: Array<BranchInfo>, remote: Array<RemoteBranchInfo>, tags: Array<RefLabel>, stashes: Array<StashEntry>, };

export type RemoteBranchInfo = { name: string, 
/**
 * The remote it is listed under, or "" when its name holds none.
 */
remote: string, name_in_remote: string, };

export type RemoteFetchOutcome = { remote: string, outcome: FetchOutcome, last_attempt_ms: number | null, last_success_ms: number | null, retry_at_ms: number | null, error_code: ErrorCode | null, error_message: string | null, metadata_error_code: ErrorCode | null, metadata_error_message: string | null, };

export type RemoteName = string & { readonly [kind]: "RemoteName" };

export type RemovalRisk = { "kind": "changes" } | { "kind": "unchecked" } | { "kind": "locked", reason: string | null, } | { "kind": "submodules" };

export type Reply = { id: ReplyId, text: string, text_html: Markup, channel: Channel, created_at: number, pending: boolean, seen: boolean, };

export type ReplyId = string & { readonly [kind]: "ReplyId" };

export type RepositoryReviews = { reviews: Array<Review>, 
/**
 * What the review new comments land in holds, or null when there is none.
 */
active: ReviewContents | null, snapshots: ReviewSnapshots, };

export type RepositoryThere = { 
/**
 * The repository as the window names it, `tailnet://<machine><path>`.
 */
name: string, 
/**
 * Its path on its machine.
 */
path: string, };

export type RevertBeginResult = { message: string | null, };

export type Review = { id: ReviewId, title: string, state: ReviewState, 
/**
 * Whether the agent may read this review through the CLI and watch: a
 * review that was sent a thread and that the user has not put away.
 */
visible_to_agent: boolean, 
/**
 * Put away by the user: listed apart in the app and unseen by the agent.
 */
archived: boolean, thread_count: number, 
/**
 * Threads still waiting on someone: sent, and open or addressed.
 */
unresolved_count: number, 
/**
 * Held threads and replies, which the agent receives when the user sends
 * the batch.
 */
pending_count: number, created_at: number, };

export type ReviewContents = { review_id: ReviewId, threads: Array<Thread>, 
/**
 * In graph order.
 */
commits: Array<SessionCommit>, };

export type ReviewId = string & { readonly [kind]: "ReviewId" };

export type ReviewSnapshots = { working_tree_snapshot: string | null, index_snapshot: string | null, };

export type ReviewState = "open" | "stale" | "settled";

export type SearchResult = { oid: string, match_types: Array<MatchType>, };

export type SessionCommit = { oid: string, short_oid: string, summary: string, 
/**
 * True for a commit Trunk made to hold uncommitted work.
 */
is_snapshot: boolean, 
/**
 * The ref naming the line of history the graph drew this commit on, so the
 * panel can gather a review's commits by branch. None off the graph.
 */
lane_ref: RefLabel | null, 
/**
 * The graph's lane colour for this commit. None off the graph.
 */
color_index: number | null, author_timestamp: number | null, 
/**
 * False when the repository no longer has the commit at all.
 */
exists: boolean, 
/**
 * True when someone added the commit to the review; false for a commit
 * that is in it only because a thread was left on it.
 */
picked: boolean, };

export type SharingKind = "other-system" | "unavailable" | "blocked-by-mapping" | "blocked-by-squatter" | "turned-off-in-login-items" | "off" | "on" | "on-not-answering" | "partly-on";

export type SharingMachine = { 
/**
 * The first label of its name on the tailnet, or its host name off a tailnet.
 */
name: string, };

export type SharingState = { kind: SharingKind, 
/**
 * Why this Mac cannot share, one for each cause.
 */
reasons: Array<string>, 
/**
 * What the sharing port maps to, when it blocks sharing.
 */
mapping: string | null, 
/**
 * What holds the listener's port, when it blocks sharing.
 */
squatter: string | null, 
/**
 * Why the listener stopped, when sharing is on and nothing answers.
 */
stopped: string | null, canTurnOn: boolean, canTurnOff: boolean, 
/**
 * This Mac, on a Mac that Tailscale or its network names.
 */
machine: SharingMachine | null, 
/**
 * How long a push still running when sharing turns off has before it is cut.
 */
cutAfterSeconds: number, };

export type SharingTurnedOff = { state: SharingState, left: Array<string>, };

export type ShownStart = { commit: CommitId, path: string, lines: LineSpan | null, };

export type ShownStep = { change: UncommittedChangeKind, };

export type Side = "Old" | "New";

export type Source = "Diff" | "FullFile";

export type SourceLineRewrite = { "kind": "frontMatter", sourceLines: number, renderedLines: number, } | { "kind": "unsupported" };

export type StashEntry = { index: number, name: string, short_name: string, oid: string, parent_oid: string | null, };

export type StateChange = { state: ThreadState, channel: Channel, 
/**
 * The commit an agent named as the fix when it claimed addressed.
 */
commit: string | null, created_at: number, };

export type TabSession = { writer: number, tabs: unknown, tabGroups: unknown, activeTabId: unknown, };

export type Thread = { id: ThreadId, review_id: ReviewId, text: string, anchor: Anchor | null, cached_excerpt: string | null, commit_oid: string | null, content_pin: ContentPin | null, 
/**
 * Where the backend most recently found the pinned block. The frontend
 * renders at this line and performs no occurrence search of its own, so
 * the two sides cannot disagree about what an occurrence is.
 */
resolved_start_line: number | null, state: ThreadState, stale: boolean, channel: Channel, 
/**
 * Held in the review's batch: the agent cannot read it until the user
 * sends the batch.
 */
pending: boolean, 
/**
 * About the whole file rather than the lines its anchor spans.
 */
whole_file: boolean, 
/**
 * Whether the thread's review holds a batch, which every comment the user
 * adds to it joins until they send it, so the card offers no way to send
 * a reply alone.
 */
batch_held: boolean, allowed_transitions: Array<ThreadState>, text_html: Markup, 
/**
 * Syntax spans for each line of `cached_excerpt`, over the line's code
 * past the gutter a diff excerpt carries, in the UTF-16 offsets the card
 * slices by. Empty when there is no excerpt.
 */
excerpt_spans: Array<Array<MergedSpan>>, replies: Array<Reply>, 
/**
 * Each state change the thread went through, oldest first, which the
 * card draws among the replies by time.
 */
history: Array<StateChange>, 
/**
 * Each move onto the rewritten copy of the thread's commit, oldest first,
 * which the card draws among the replies by time like a state change.
 */
follows: Array<ThreadFollow>, 
/**
 * Wall-clock seconds when the root comment was submitted, which the card
 * shows as an age beside the author, as each reply shows its own.
 */
created_at: number, };

export type ThreadFollow = { from: string, to: string, created_at: number, };

export type ThreadId = string & { readonly [kind]: "ThreadId" };

export type ThreadState = "open" | "addressed" | "done" | "dismissed";

export type TrackedFile = { path: string, 
/**
 * Whether a staged or unstaged change touches this file.
 */
changed: boolean, };

export type UncommittedChangeKind = "staged" | "unstaged" | "untracked" | "stashed" | "keptByReview";

export type UndoResult = { 
/**
 * Where the undo left HEAD. A redo restores the undone commit onto this
 * position and nowhere else: replayed after a checkout, a reset or a new
 * commit it would move the branch off that history, so the caller carries
 * this to tell the two apart.
 */
head_oid: CommitId, 
/**
 * The commit the undo took back. Redo moves the branch back to it, so the
 * same commit returns rather than a new one built from today's index.
 */
undone_oid: CommitId, };

export type Unreached = "not_sharing" | "no_answer" | "other_version" | "full" | "busy" | "not_serving" | "broken_sharing" | "other";

export type UpdatePermit = string & { readonly [kind]: "UpdatePermit" };

export type UpdatePhase = "manual" | "idle" | "checking" | "available" | "downloading" | "ready" | "preparing" | "installing" | "recovery";

export type UpdateStatus = { phase: UpdatePhase, current_version: string, version: string | null, notes: string | null, message: string | null, downloaded: number, total: number | null, eligible: boolean, adopted: boolean, };

export type WorkingTreeStatus = { unstaged: Array<FileStatus>, staged: Array<FileStatus>, conflicted: Array<FileStatus>, };

export const THREAD_STATES: readonly ThreadState[] = ["open","addressed","done","dismissed"];

export const SETTLED_THREAD_STATES: readonly ThreadState[] = ["done","dismissed"];

export interface CommandReplies {
	add_commit_thread: void;
	add_current_file_thread: void;
	add_reply: void;
	add_review_commit: void;
	add_thread: void;
	amend_commit: void;
	archive_review: void;
	branch_hold: BranchHold;
	cancel_remote_op: void;
	canonical_repo_path: string;
	check_undo_available: boolean;
	checkout_branch: void;
	checkout_commit: void;
	checkout_remote_branch: BranchName;
	cherry_pick: void;
	cherry_pick_abort: void;
	cherry_pick_continue: Conclusion;
	close_repo: void;
	commit_stat: DiffStat;
	commits_only_on_branch: number;
	compare_stat: DiffStat;
	create_branch: void;
	create_commit: void;
	create_review: ReviewId;
	create_tag: void;
	delete_branch: DeletedBranch;
	delete_draft: void;
	delete_remote_branch: void;
	delete_remote_tag: void;
	delete_reply: void;
	delete_review: void;
	delete_tag: void;
	delete_thread: void;
	diff_commit_file: Array<FileDiff>;
	diff_compare_file: Array<FileDiff>;
	diff_staged: Array<FileDiff>;
	diff_unstaged: Array<FileDiff>;
	discard_all: void;
	discard_file: void;
	discard_files: void;
	discard_hunk: LineActionOutcome;
	discard_lines: LineActionOutcome;
	edit_reply: void;
	edit_thread: void;
	enclosing_repository: string | null;
	ensure_review_snapshot: string;
	fast_forward_to: void;
	file_history: FileHistory;
	file_history_starts: Array<FileStart>;
	file_version: Array<FileDiff>;
	force_close_repo: void;
	generate_review_doc: string;
	get_commit_detail: CommitDetail;
	get_commit_graph: GraphResponse | null;
	get_commit_stats: { [key in CommitId]: DiffStat };
	get_dirty_counts: DirtyCounts;
	get_draft: Draft | null;
	get_file_label_style: FileLabelStyle;
	get_head_commit_message: HeadCommitMessage;
	get_merge_base: MergeBaseView;
	get_merge_message: string | null;
	get_merge_sides: MergeSides;
	get_operation_state: OperationInfo;
	get_push_target: PushTarget;
	get_rebase_todo: RebaseTodo;
	get_status: WorkingTreeStatus;
	get_user_name: string | null;
	get_wip_diff_stats: DiffStat;
	git_fetch: FetchReport | null;
	git_fetch_background: FetchReport;
	git_pull: FetchReport | null;
	git_push: void;
	git_push_force: void;
	git_push_publish: void;
	head_oid: CommitId | null;
	highlight_merge_output: { [key in number]: Array<MergedSpan> } | null;
	history_press: HistoryPress;
	line_credits: LineCredits;
	line_history: LineHistory;
	list_commit_files: Array<FileDiff>;
	list_compare_files: Array<FileDiff>;
	list_fonts: Array<FontFamily>;
	list_macs: Macs;
	list_refs: RefsResponse;
	list_remotes: Array<RemoteName>;
	list_stashes: Array<StashEntry>;
	list_tracked_files: Array<TrackedFile>;
	machine_folder: FolderThere;
	machine_recent_repositories: Recent;
	mark_conflicts_resolved: void;
	mark_replies_seen: number;
	merge_abort: void;
	merge_branch_begin: MergeBeginResult;
	merge_continue: void;
	open_current_file: Array<FileDiff>;
	open_repo: void;
	perf_append: void;
	perf_reset: string;
	prefs_get: unknown;
	prefs_open_tabs: TabSession;
	prefs_set: void;
	prefs_set_tabs: void;
	prepare_mark_resolved: MarkConfirmation;
	publish_branch: void;
	push_branch: void;
	push_tag: void;
	read_review: ReviewContents;
	read_reviews: RepositoryReviews;
	rebase_abort: void;
	rebase_branch: void;
	rebase_continue: void;
	rebase_skip: void;
	reconnect_machine: void;
	redo_branch_delete: DeletedBranch;
	redo_commit: void;
	refresh_commit_graph: GraphResponse | null;
	refresh_thread_ref_staleness: number;
	refresh_thread_staleness: number;
	remove_review_commit: void;
	rename_branch: void;
	rename_review: void;
	render_comment_preview: Markup;
	render_markdown_diff: MarkdownDiff;
	reset_to_commit: void;
	resolve_commit_hashes: { [key in string]: CommitId };
	resolve_ref: CommitId;
	resolve_thread_refs: Array<CommentResolution>;
	resolve_threads: Array<CommentResolution>;
	restore_branch: void;
	revert_abort: void;
	revert_commit_begin: RevertBeginResult;
	revert_continue: Conclusion;
	save_draft: void;
	save_merge_result: void;
	search_commits: Array<SearchResult>;
	seed_review_range: void;
	send_review: void;
	set_active_review: void;
	set_ref_visibility: GraphResponse;
	set_thread_state: void;
	set_traffic_light_zoom: void;
	sharing_open_login_items: void;
	sharing_state: SharingState;
	sharing_turn_off: SharingTurnedOff;
	sharing_turn_on: SharingState;
	stage_all: void;
	stage_file: void;
	stage_files: void;
	stage_hunk: LineActionOutcome;
	stage_lines: LineActionOutcome;
	start_interactive_rebase: RebaseStartResult;
	stash_apply: void;
	stash_drop: void;
	stash_pop: void;
	stash_save: void;
	unarchive_review: void;
	undo_commit: UndoResult;
	unstage_all: void;
	unstage_file: void;
	unstage_files: void;
	unstage_hunk: LineActionOutcome;
	unstage_lines: LineActionOutcome;
	updates_abort: UpdateStatus;
	updates_cancel: UpdateStatus;
	updates_check: UpdateStatus;
	updates_download: UpdateStatus;
	updates_drained: void;
	updates_enable: UpdateStatus;
	updates_install: void;
	updates_prepare: UpdatePermit;
	updates_ready: UpdateStatus;
	updates_resume: void;
	updates_status: UpdateStatus;
}
