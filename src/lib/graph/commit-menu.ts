import { copySha } from "../clipboard.js";
import type { RebasePreviewTarget, ResetMode } from "../command-arguments.js";
import type { GraphCommit } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import type { FormRequest } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { type MenuGroup, type MenuOpener, popupMenu } from "../native-menu.js";
import { integrationEntries } from "../refs/branch-menu.js";
import { checkOutDetached } from "../refs/checkout.js";
import { canFastForward } from "../refs/fast-forward.js";
import {
	cherryPick,
	copyMessage,
	fastForwardTo,
	newBranchForm,
	newTagForm,
	resetTo,
	revertCommit,
} from "./commit-actions.js";
import type { ComparedCommits } from "./compare-select.js";

interface RangeBase {
	readonly oid: string | null;
	set(oid: string | null): void;
}

export interface CommitMenuView {
	readonly repoPath: string;
	readonly commits: readonly GraphCommit[];
	readonly head: string | null;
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
	opener: MenuOpener,
): Promise<void> {
	await popupMenu(
		[
			branchGroup(commit, view),
			moveBranchGroup(commit, view),
			compareGroup(commit, view),
			reviewGroup(commit, view),
			copyGroup(commit, view),
			createGroup(commit, view),
			applyGroup(commit, view),
			resetGroup(commit, view),
		],
		opener,
	);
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

function moveBranchGroup(
	commit: GraphCommit,
	{ repoPath, commits, head, openRebaseEditor }: CommitMenuView,
): MenuGroup {
	if (head === null || commit.is_stash || commit.is_head) return [];

	const tip = commits.find((row) => row.is_head)?.oid;
	const fastForward =
		tip === undefined
			? []
			: [
					{
						text: `Fast-forward ${head} to Here`,
						enabled: canFastForward(commits, { head: tip, target: commit.oid }),
						action: () => fastForwardTo(repoPath, { targetOid: commit.oid }),
					},
				];

	return [
		...fastForward,
		{
			text: "Interactive Rebase…",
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
			text: "Compare with Selected Commit",
			action: () => compare({ baseOid: selected, targetOid: oid }),
		},
	];
}

function reviewGroup(
	{ oid }: GraphCommit,
	{ repoPath: path, inReview, rangeBase }: CommitMenuView,
): MenuGroup {
	const member = inReview(oid);
	const membership = {
		text: member ? "Remove from Review" : "Add to Review",
		action: () =>
			safeInvoke(member ? "remove_review_commit" : "add_review_commit", {
				path,
				oid,
			}).catch((error: unknown) =>
				reportErrorToast(error, "Could not update the review"),
			),
	};
	const baseOid = rangeBase.oid;
	if (baseOid === null) {
		return [
			membership,
			{ text: "Set as Review Base", action: () => rangeBase.set(oid) },
		];
	}

	return [
		membership,
		{
			text: "Add Range to Review",
			action: async () => {
				try {
					await safeInvoke("seed_review_range", { path, baseOid, tipOid: oid });
				} catch (error) {
					reportErrorToast(error, "Could not add the range to the review");
				} finally {
					rangeBase.set(null);
				}
			},
		},
		{ text: "Clear Review Base", action: () => rangeBase.set(null) },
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
			text: "Checkout Commit…",
			action: () => checkOutDetached(repoPath, commit),
		},
		{
			text: "Create Branch…",
			action: () => ask(newBranchForm(repoPath, commit)),
		},
		{
			text: "Create Tag…",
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
			text: "Reset…",
			groups: [
				RESET_MODES.map(({ text, mode }) => ({
					text,
					action: () => resetTo(repoPath, commit, { mode, head }),
				})),
			],
		},
	];
}
