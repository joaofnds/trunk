import type { RebasePreviewTarget, TagName } from "../command-arguments.js";
import type { BranchName } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import type { FormRequest } from "../form-request.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { type MenuGroup, popupMenu } from "../native-menu.js";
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
	readonly head: string | undefined;
	readonly remoteState: RemoteState;
	readonly openMessageEditor: OpenMessageEditor;
	readonly openRebaseEditor: (target: RebasePreviewTarget) => void;
	readonly ask: (form: FormRequest) => void;
	readonly checkOut: (ref: BranchRef) => void;
	readonly onScreen: () => boolean;
	readonly onchanged?: () => Promise<void>;
}

export async function showRefMenu(
	ref: GraphRef,
	view: RefMenuView,
): Promise<void> {
	if (ref.refType === "LocalBranch") {
		const groups = await localBranchGroups(ref, view);
		await popupMenu(groups);
	} else if (ref.refType === "RemoteBranch") {
		await popupMenu(remoteBranchGroups(ref, view));
	} else if (ref.refType === "Tag") {
		await showTagMenu(ref.shown, view);
	}
}

async function localBranchGroups(
	ref: LocalBranchRef,
	view: RefMenuView,
): Promise<MenuGroup[]> {
	const { repoPath, remoteState } = view;
	const { shown, isHead } = ref;
	const others = isHead ? [] : [checkoutGroup(ref, view), together(ref, view)];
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
				action: () => view.ask(renameForm(repoPath, shown, view.onchanged)),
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
		together(ref, view),
		[
			{
				text: "Delete",
				enabled: view.remoteState.running === null,
				action: () => removeRemoteBranch(ref.shown, view),
			},
		],
	];
}

function checkoutGroup(ref: BranchRef, view: RefMenuView): MenuGroup {
	return [{ text: `Checkout ${ref.shown}`, action: () => view.checkOut(ref) }];
}

function together(ref: BranchRef, view: RefMenuView): MenuGroup {
	if (view.head === undefined) return [];

	return [
		...integrationEntries(ref, { ...view, onDone: view.onchanged }),
		interactiveRebaseEntry(ref, view.openRebaseEditor),
	];
}

async function showTagMenu(
	tag: TagName,
	{ repoPath, remoteState, onchanged }: RefMenuView,
): Promise<void> {
	const remotes = await listRemotes(repoPath);
	await popupTagMenu(
		tagMenuEntriesOf(tag, remotes, remoteState.running !== null),
		async (action) => {
			if (await runTagAction(repoPath, tag, action, remoteState)) {
				await onchanged?.();
			}
		},
	);
}

async function removeRemoteBranch(
	branch: string,
	{ repoPath, remoteState, onchanged }: RefMenuView,
): Promise<void> {
	if (await deleteRemoteBranch(repoPath, { branchName: branch }, remoteState)) {
		await onchanged?.();
	}
}

async function removeBranch(
	branch: BranchName,
	{ repoPath, onScreen, onchanged }: RefMenuView,
): Promise<void> {
	try {
		const outcome = await deleteBranch(repoPath, branch);
		if (outcome.kind === "declined") return;

		if (onScreen()) await onchanged?.();
		if (onScreen()) showToast(outcome.report, "success");
	} catch (e) {
		if (onScreen()) reportErrorToast(e, "Failed to delete branch");
	}
}

function renameForm(
	repoPath: string,
	branch: BranchName,
	onrenamed?: () => Promise<void>,
): FormRequest {
	return {
		title: "Rename Branch",
		confirmLabel: "Rename branch",
		fields: [
			{
				key: "name",
				label: "New name",
				required: true,
				defaultValue: branch,
			},
		],
		onsubmit: async ({ name }) => {
			if (await renameBranch(repoPath, { from: branch, to: name })) {
				await onrenamed?.();
			}
		},
	};
}
