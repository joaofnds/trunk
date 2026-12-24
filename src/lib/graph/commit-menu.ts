import { copySha } from "../clipboard.js";
import type { RebasePreviewTarget, ResetMode } from "../command-arguments.js";
import type { GraphCommit } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import type { FormRequest } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { type MenuGroup, popupMenu } from "../native-menu.js";
import { integrationEntries } from "../refs/branch-menu.js";
import { canFastForward } from "../refs/fast-forward.js";
import { applyStash, dropStash, popStash } from "../staging/stash-actions.js";
import {
	checkOutCommit,
	cherryPick,
	copyMessage,
	fastForwardTo,
	newBranchForm,
	newTagForm,
	resetTo,
	revertCommit,
} from "./commit-actions.js";
import type { ComparedCommits } from "./compare-select.js";

/** The base of the range of commits the user is choosing for the review. */
interface RangeBase {
	readonly oid: string | null;
	set(oid: string | null): void;
}

export interface CommitMenuView {
	readonly repoPath: string;
	readonly commits: readonly GraphCommit[];
	/** The branch checked out, or undefined while HEAD is detached. */
	readonly head: string | undefined;
	/** The commit whose details are on show. */
	readonly selected: string | null;
	readonly inReview: (oid: string) => boolean;
	readonly rangeBase: RangeBase;
	readonly compare: (commits: ComparedCommits) => void;
	readonly openMessageEditor: OpenMessageEditor;
	readonly openRebaseEditor: (target: RebasePreviewTarget) => void;
	readonly ask: (form: FormRequest) => void;
}

const RESET_MODES: readonly { text: string; mode: ResetMode }[] = [
	{ text: "Soft", mode: "soft" },
	{ text: "Mixed", mode: "mixed" },
	{ text: "Hard", mode: "hard" },
];

export async function showCommitMenu(
	commit: GraphCommit,
	view: CommitMenuView,
): Promise<void> {
	await popupMenu([
		branchGroup(commit, view),
		moveBranchGroup(commit, view),
		compareGroup(commit, view),
		reviewGroup(commit, view),
		copyGroup(commit, view),
		createGroup(commit, view),
		applyGroup(commit, view),
		resetGroup(commit, view),
	]);
}

export async function showStashMenu(
	repoPath: string,
	{ oid, summary }: GraphCommit,
): Promise<void> {
	await popupMenu([
		[
			{ text: "Pop", action: () => popStash(repoPath, { oid }) },
			{ text: "Apply", action: () => applyStash(repoPath, { oid }) },
			{
				text: "Drop",
				action: () => dropStash(repoPath, { oid, message: summary }),
			},
		],
	]);
}

function branchGroup(commit: GraphCommit, view: CommitMenuView): MenuGroup {
	const branch = commit.refs.find(
		(ref) => ref.ref_type === "LocalBranch" && !ref.is_head,
	);
	if (branch === undefined) return [];

	return integrationEntries(
		{ shown: branch.short_name, refName: branch.name },
		view,
	);
}

/** What moves the checked-out branch over this commit, for every commit it is
 *  not already on. */
function moveBranchGroup(
	commit: GraphCommit,
	{ repoPath, commits, head, openRebaseEditor }: CommitMenuView,
): MenuGroup {
	if (head === undefined || commit.is_stash || commit.is_head) return [];

	const tip = commits.find((row) => row.is_head)?.oid;
	const fastForward =
		tip === undefined
			? []
			: [
					{
						text: `Fast-forward ${head} to here`,
						enabled: canFastForward(commits, { head: tip, target: commit.oid }),
						action: () => fastForwardTo(repoPath, { targetOid: commit.oid }),
					},
				];

	return [
		...fastForward,
		{
			text: "Interactive Rebase...",
			// Off HEAD's first-parent line the listing spans a divergent branch, and
			// git would silently move the checked-out branch onto it. From a merge,
			// the range holds that merge, which the backend refuses.
			enabled: commit.in_head_chain && !commit.is_merge,
			action: () => openRebaseEditor({ kind: "commit", oid: commit.oid }),
		},
	];
}

function compareGroup(
	{ oid }: GraphCommit,
	{ selected, compare }: CommitMenuView,
): MenuGroup {
	if (selected === null || selected === oid) return [];

	return [
		{
			text: "Compare with selected commit",
			action: () => compare({ baseOid: selected, targetOid: oid }),
		},
	];
}

/** Always offered, since adding a commit starts a review where none is active. */
function reviewGroup(
	{ oid }: GraphCommit,
	{ repoPath: path, inReview, rangeBase }: CommitMenuView,
): MenuGroup {
	const member = inReview(oid);
	const membership = {
		text: member ? "Remove from review" : "Add to review",
		action: () =>
			safeInvoke(member ? "remove_review_commit" : "add_review_commit", {
				path,
				oid,
			}).catch((e: unknown) => reportErrorToast(e, "Failed to update review")),
	};
	const baseOid = rangeBase.oid;
	if (baseOid === null) {
		return [
			membership,
			{ text: "Set as review base", action: () => rangeBase.set(oid) },
		];
	}

	return [
		membership,
		{
			text: "Add range to review",
			action: async () => {
				try {
					await safeInvoke("seed_review_range", { path, baseOid, tipOid: oid });
				} catch (e) {
					reportErrorToast(e, "Failed to seed range");
				} finally {
					rangeBase.set(null);
				}
			},
		},
		{ text: "Clear review base", action: () => rangeBase.set(null) },
	];
}

function copyGroup(
	commit: GraphCommit,
	{ repoPath }: CommitMenuView,
): MenuGroup {
	return [
		{ text: "Copy SHA", action: () => copySha(commit.oid) },
		{ text: "Copy Message", action: () => copyMessage(repoPath, commit) },
	];
}

function createGroup(
	commit: GraphCommit,
	{ repoPath, ask }: CommitMenuView,
): MenuGroup {
	return [
		{
			text: "Checkout Commit...",
			action: () => checkOutCommit(repoPath, commit),
		},
		{
			text: "Create Branch...",
			action: () => ask(newBranchForm(repoPath, commit)),
		},
		{
			text: "Create Tag...",
			action: () => ask(newTagForm(repoPath, commit)),
		},
	];
}

function applyGroup(
	commit: GraphCommit,
	{ repoPath, openMessageEditor }: CommitMenuView,
): MenuGroup {
	const enabled = !commit.is_merge;

	return [
		{
			text: "Cherry-pick",
			enabled,
			action: () => cherryPick(repoPath, commit),
		},
		{
			text: "Revert",
			enabled,
			action: () => revertCommit(repoPath, commit, openMessageEditor),
		},
	];
}

function resetGroup(
	commit: GraphCommit,
	{ repoPath, head }: CommitMenuView,
): MenuGroup {
	return [
		{
			text: "Reset...",
			groups: [
				RESET_MODES.map(({ text, mode }) => ({
					text,
					action: () => resetTo(repoPath, commit, { mode, head }),
				})),
			],
		},
	];
}
