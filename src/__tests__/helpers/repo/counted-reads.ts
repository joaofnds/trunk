import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { REPO_CHANGE_DELAY_MS } from "../../../lib/coalesced-task.js";
import { makeCommit } from "../factories.js";
import { graphOf } from "../graph-commits.js";
import { repliesShown } from "../replies-shown.js";
import type { RepoViewFiles } from "./repo-view-files.js";

export const firstCommitAt = (revision: number) =>
	graphOf([makeCommit({ oid: "first", summary: `revision ${revision}` })], {
		revision,
	});

const READS = [
	"get_commit_graph",
	"get_graph_prefix",
	"refresh_commit_graph",
	"get_status",
	"get_wip_diff_stats",
	"list_stashes",
	"get_operation_state",
	"diff_unstaged",
] as const;

export async function readsAfter(
	host: RepoViewFiles,
	scheduler: FakeScheduler,
	change: () => Promise<void>,
) {
	await repliesShown();
	scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
	await repliesShown();
	const from = host.requests.length;

	await change();
	await repliesShown();
	scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
	await repliesShown();
	scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
	await repliesShown();

	const sent = host.commands.slice(from);

	return READS.filter((read) => sent.includes(read)).map((read) => [
		read,
		sent.filter((command) => command === read).length,
	]);
}

export async function reportRefs(host: RepoViewFiles, revision: number) {
	await host.emitRepoChanged("/repo", {
		kind: "refs",
		revision: revision,
		worktree_context_changed: false,
	});
}
