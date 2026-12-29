import type { RebasePreviewTarget, TagName } from "../command-arguments.js";
import type { BranchName } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { type FormRequest, typedInto } from "../form-request.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { type MenuGroup, type MenuOpener, popupMenu } from "../native-menu.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import { showToast } from "../toast.svelte.js";
import { deleteBranch } from "./branch-delete.js";
import { integrationEntries, interactiveRebaseEntry } from "./branch-menu.js";
import {
	branchRemoteMenuGroup,
	deleteRemoteBranch,
	listRemotes,
	renameBranch,
	runTagAction,
} from "./ref-actions.js";
import type {
	BranchRef,
	GraphRef,
	LocalBranchRef,
	RemoteBranchRef,
} from "./shown-ref.js";
import { popupTagMenu, tagMenuEntriesOf } from "./tag-menu.js";

export interface RefPointer {
	readonly openMenu: (event: MouseEvent, ref: GraphRef) => void;
	readonly checkOut: (event: MouseEvent, ref: BranchRef) => void;
	readonly onfocus: () => void;
}

interface RefMenuView {
	readonly repoPath: string;
	readonly head: string | null;
	readonly remoteState: RemoteState;
	readonly openMessageEditor: OpenMessageEditor;
	readonly openRebaseEditor: (target: RebasePreviewTarget) => void;
	readonly ask: (form: FormRequest) => void;
	readonly checkOut: (ref: BranchRef) => void;
	readonly onScreen: () => boolean;
}

export async function showRefMenu(
	ref: GraphRef,
	view: RefMenuView,
	opener: MenuOpener,
): Promise<void> {
	if (ref.refType === "LocalBranch") {
		const groups = await localBranchGroups(ref, view);
		await popupMenu(groups, opener);
	} else if (ref.refType === "RemoteBranch") {
		await popupMenu(remoteBranchGroups(ref, view), opener);
	} else if (ref.refType === "Tag") {
		await showTagMenu(ref.shown, view, opener);
	}
}

async function localBranchGroups(
	ref: LocalBranchRef,
	view: RefMenuView,
): Promise<MenuGroup[]> {
	const { repoPath, remoteState } = view;
	const { shown, isHead } = ref;
	const others = isHead
		? []
		: [checkoutGroup(ref, view), mergeAndRebaseEntries(ref, view)];
	const remote = await branchRemoteMenuGroup(
		repoPath,
		shown,
		isHead,
		remoteState,
	);

	return [
		...others,
		remote,
		[
			{
				text: "Rename…",
				action: () => view.ask(renameForm(repoPath, shown)),
			},
		],
		[
			{
				text: "Delete",
				enabled: !isHead,
				action: () => removeBranch(shown, view),
			},
		],
	];
}

function remoteBranchGroups(
	ref: RemoteBranchRef,
	view: RefMenuView,
): MenuGroup[] {
	return [
		checkoutGroup(ref, view),
		mergeAndRebaseEntries(ref, view),
		[
			{
				text: "Delete",
				enabled: view.remoteState.running === null,
				action: () =>
					deleteRemoteBranch(
						view.repoPath,
						{ branchName: ref.shown },
						view.remoteState,
					),
			},
		],
	];
}

function checkoutGroup(ref: BranchRef, view: RefMenuView): MenuGroup {
	return [{ text: `Checkout ${ref.shown}`, action: () => view.checkOut(ref) }];
}

function mergeAndRebaseEntries(ref: BranchRef, view: RefMenuView): MenuGroup {
	if (view.head === null) return [];

	return [
		...integrationEntries(ref, view),
		interactiveRebaseEntry(ref, view.openRebaseEditor),
	];
}

async function showTagMenu(
	tag: TagName,
	{ repoPath, remoteState }: RefMenuView,
	opener: MenuOpener,
): Promise<void> {
	const remotes = await listRemotes(repoPath);
	await popupTagMenu(
		tagMenuEntriesOf(tag, remotes, {
			remoteBusy: remoteState.running !== null,
		}),
		(action) => runTagAction(repoPath, tag, action, remoteState),
		opener,
	);
}

async function removeBranch(
	branch: BranchName,
	{ repoPath, onScreen }: RefMenuView,
): Promise<void> {
	try {
		const outcome = await deleteBranch(repoPath, branch);
		if (outcome.kind === "declined" || !onScreen()) return;

		showToast(outcome.report, "success");
	} catch (error) {
		if (onScreen()) reportErrorToast(error, "Could not delete the branch");
	}
}

function renameForm(repoPath: string, branch: BranchName): FormRequest {
	return {
		title: "Rename Branch",
		confirmLabel: "Rename Branch",
		fields: [
			{
				key: "name",
				label: "New name",
				required: true,
				defaultValue: branch,
			},
		],
		onsubmit: (values) =>
			renameBranch(repoPath, { from: branch, to: typedInto(values, "name") }),
	};
}
