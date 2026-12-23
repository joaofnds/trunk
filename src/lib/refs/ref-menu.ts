import type { RebasePreviewTarget } from "../command-arguments.js";
import type { RefLabel, RefType } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import type { FormRequest } from "../form-request.js";
import { type MenuGroup, popupMenu } from "../native-menu.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import { showToast } from "../toast.svelte.js";
import type { OverlayRefPill } from "../types.js";
import { deleteBranch } from "./branch-delete.js";
import {
	integrationEntries,
	interactiveRebaseEntry,
	type MenuRef,
	type OpenMessageEditor,
} from "./branch-menu.js";
import { checkOutLocalBranch, checkOutRemoteBranch } from "./checkout.js";
import {
	branchRemoteMenuGroup,
	deleteRemoteBranch,
	listRemotes,
	renameBranch,
	runTagAction,
} from "./ref-actions.js";
import { popupTagMenu, tagMenuEntriesOf } from "./tag-menu.js";

/** A ref drawn on a commit, as the actions on it need it. */
export interface GraphRef extends MenuRef {
	readonly refType: RefType;
	readonly isHead: boolean;
}

/** What the pointer does to a ref drawn in the graph. */
export interface RefPointer {
	readonly openMenu: (event: MouseEvent, ref: GraphRef) => void;
	readonly checkOut: (event: MouseEvent, ref: GraphRef) => void;
	/** Hands back the focus a press took, since the list holds the keys. */
	readonly onfocus: () => void;
}

interface RefMenuView {
	readonly repoPath: string;
	/** The branch checked out, or undefined while HEAD is detached. */
	readonly head: string | undefined;
	readonly remoteState: RemoteState;
	readonly openMessageEditor?: OpenMessageEditor;
	readonly openRebaseEditor?: (target: RebasePreviewTarget) => void;
	readonly ask: (form: FormRequest) => void;
	readonly checkOut: (ref: GraphRef) => void;
	/** Whether the view the menu opened from is still on screen. */
	readonly onScreen: () => boolean;
	/** Runs once an entry has changed a ref here. */
	readonly onchanged?: () => Promise<void>;
}

export function refOfPill(pill: OverlayRefPill): GraphRef {
	return {
		refName: pill.name,
		shown: pill.label,
		refType: pill.refType,
		isHead: pill.isHead,
	};
}

export function refOfLabel(label: RefLabel): GraphRef {
	return {
		refName: label.name,
		shown: label.short_name,
		refType: label.ref_type,
		isHead: label.is_head,
	};
}

/** Whether a double-click on a ref of this type checks it out. */
export function checksOut(refType: RefType): boolean {
	return refType === "LocalBranch" || refType === "RemoteBranch";
}

export async function checkOutRef(path: string, ref: GraphRef): Promise<void> {
	if (ref.isHead) return;

	if (ref.refType === "RemoteBranch")
		await checkOutRemoteBranch(path, ref.refName);
	else await checkOutLocalBranch(path, ref.shown);
}

export async function showRefMenu(
	ref: GraphRef,
	view: RefMenuView,
): Promise<void> {
	if (ref.refType === "LocalBranch")
		await popupMenu(await localBranchGroups(ref, view));
	else if (ref.refType === "RemoteBranch")
		await popupMenu(remoteBranchGroups(ref, view));
	else if (ref.refType === "Tag") await showTagMenu(ref.shown, view);
}

async function localBranchGroups(
	ref: GraphRef,
	view: RefMenuView,
): Promise<MenuGroup[]> {
	const { repoPath, remoteState } = view;
	const { shown, isHead } = ref;
	const others = isHead ? [] : [checkoutGroup(ref, view), together(ref, view)];

	return [
		...others,
		await branchRemoteMenuGroup(repoPath, shown, isHead, remoteState),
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

function remoteBranchGroups(ref: GraphRef, view: RefMenuView): MenuGroup[] {
	return [
		checkoutGroup(ref, view),
		together(ref, view),
		[
			{
				text: "Delete",
				enabled: !view.remoteState.isRunning,
				action: () => removeRemoteBranch(ref.shown, view),
			},
		],
	];
}

function checkoutGroup(ref: GraphRef, view: RefMenuView): MenuGroup {
	return [{ text: `Checkout ${ref.shown}`, action: () => view.checkOut(ref) }];
}

/** What brings the ref and the checked-out branch together, or nothing while
 *  HEAD is detached. */
function together(ref: GraphRef, view: RefMenuView): MenuGroup {
	if (view.head === undefined) return [];

	return [
		...integrationEntries(ref, { ...view, onDone: view.onchanged }),
		interactiveRebaseEntry(ref, view.openRebaseEditor),
	];
}

async function showTagMenu(
	tag: string,
	{ repoPath, remoteState, onchanged }: RefMenuView,
): Promise<void> {
	const remotes = await listRemotes(repoPath);
	await popupTagMenu(
		tagMenuEntriesOf(tag, remotes, remoteState.isRunning),
		async (action) => {
			if (await runTagAction(repoPath, tag, action, remoteState))
				await onchanged?.();
		},
	);
}

async function removeRemoteBranch(
	branch: string,
	{ repoPath, remoteState, onchanged }: RefMenuView,
): Promise<void> {
	if (await deleteRemoteBranch(repoPath, branch, remoteState))
		await onchanged?.();
}

async function removeBranch(
	branch: string,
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

/** Asks for a branch's new name. `onrenamed` runs once it has one. */
function renameForm(
	repoPath: string,
	branch: string,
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
			if (await renameBranch(repoPath, { from: branch, to: name }))
				await onrenamed?.();
		},
	};
}
