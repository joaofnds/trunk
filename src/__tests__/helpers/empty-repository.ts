import type {
	CommandReplies,
	SharingState,
} from "../../lib/command-replies.js";
import { NO_UPDATES } from "./no-updates.js";

const SHARING_OFF: SharingState = {
	kind: "off",
	reasons: [],
	mapping: null,
	squatter: null,
	stopped: null,
	canTurnOn: true,
	canTurnOff: false,
	machine: null,
	cutAfterSeconds: 60,
};

/** What the backend answers over a repository with no commit, change or review,
 *  on a machine that shares nothing. A command with nothing to say answers null. */
export const EMPTY_REPOSITORY: {
	readonly [C in keyof CommandReplies]?: CommandReplies[C] | null;
} = {
	open_repo: null,
	close_repo: null,
	set_traffic_light_zoom: null,
	updates_drained: null,
	updates_resume: null,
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
		revision: 1,
		checked: true,
	},
	get_commit_stats: {},
	get_wip_diff_stats: { files_changed: 0, insertions: 0, deletions: 0 },
	list_refs: { local: [], remote: [], tags: [], stashes: [] },
	list_stashes: [],
	list_reviews: [],
	list_threads: [],
	list_session_commits: [],
	resolve_threads: [],
	diff_unstaged: [],
	get_active_review: null,
	get_review_snapshots: { working_tree_snapshot: null, index_snapshot: null },
	get_status: { unstaged: [], staged: [], conflicted: [] },
	get_dirty_counts: {
		staged: 0,
		unstaged: 0,
		conflicted: 0,
		modified: 0,
		new: 0,
		deleted: 0,
		renamed: 0,
		typechange: 0,
	},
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
