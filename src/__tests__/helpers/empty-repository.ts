import type { CommandReplies } from "../../lib/command-replies.js";
import { CLEAN } from "./dirty-counts.js";
import { NO_UPDATES } from "./no-updates.js";
import { aSharingState } from "./sharing-fixture.js";

const SHARING_OFF = aSharingState({ machine: null });

/** What the backend answers over a repository with no commit, change or review,
 *  on a machine that shares nothing. */
export const EMPTY_REPOSITORY: {
	readonly [C in keyof CommandReplies]?: CommandReplies[C];
} = {
	open_repo: undefined,
	close_repo: undefined,
	set_traffic_light_zoom: undefined,
	updates_drained: undefined,
	updates_resume: undefined,
	get_user_name: null,
	head_oid: null,
	highlight_merge_output: null,
	check_undo_available: false,
	get_push_target: { remote: null, branch: null },
	sharing_state: SHARING_OFF,
	list_macs: { kind: "no_tailscale" },
	updates_status: NO_UPDATES,
	updates_ready: NO_UPDATES,
	updates_check: NO_UPDATES,
	updates_abort: NO_UPDATES,
	refresh_thread_staleness: 0,
	refresh_thread_ref_staleness: 0,
	get_commit_graph: {
		commits: [],
		max_columns: 0,
		has_more: false,
		revision: 1,
		checked: true,
	},
	get_commit_stats: {},
	get_wip_diff_stats: { files_changed: 0, insertions: 0, deletions: 0 },
	list_refs: { local: [], remote: [], tags: [], stashes: [] },
	list_stashes: [],
	read_reviews: {
		reviews: [],
		active: null,
		snapshots: { working_tree_snapshot: null, index_snapshot: null },
	},
	resolve_threads: [],
	diff_unstaged: null,
	get_status: { unstaged: [], staged: [], conflicted: [] },
	get_dirty_counts: CLEAN,
	get_operation_state: {
		op_type: "None",
		source_branch: null,
		target_branch: null,
		onto_oid: null,
		progress: null,
		rebase_message: null,
		commit: null,
	},
};
