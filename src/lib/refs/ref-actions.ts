import type { CommandArguments, TagName } from "../command-arguments.js";
import type { BranchName, RemoteName } from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { errorMessage, reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import type { MenuGroup } from "../native-menu.js";
import { remoteErrorMessage } from "../remote/remote-error.js";
import {
	pullCheckedOut,
	pushCheckedOut,
	refusedWhileRunning,
	whileRemoteRuns,
} from "../remote/remote-op.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import { showToast } from "../toast.svelte.js";
import type { TagAction } from "./tag-menu.js";

export async function deleteRemoteBranch(
	repoPath: string,
	branchName: string,
	remoteState: RemoteState,
): Promise<boolean> {
	if (refusedWhileRunning(remoteState)) return false;
	try {
		const confirmed = await ask(
			`Delete remote branch '${forDisplay(branchName)}'? This will remove it from the remote.`,
			{ title: "Delete Remote Branch", kind: "warning", okLabel: "Delete" },
		);
		if (!confirmed) return false;

		await whileRemoteRuns(remoteState, "push", () =>
			safeInvoke("delete_remote_branch", { path: repoPath, branchName }),
		);
	} catch (e) {
		reportErrorToast(e, "Failed to delete remote branch");
		return false;
	}

	showToast(`Deleted remote branch ${branchName}`, "success");
	return true;
}

export async function deleteTag(
	repoPath: string,
	tagName: TagName,
): Promise<boolean> {
	try {
		const confirmed = await ask(
			`Delete tag '${forDisplay(tagName)}'? This cannot be undone.`,
			{ title: "Delete Tag", kind: "warning", okLabel: "Delete" },
		);
		if (!confirmed) return false;

		await safeInvoke("delete_tag", { path: repoPath, tagName });
	} catch (e) {
		reportErrorToast(e, "Failed to delete tag");
		return false;
	}

	showToast(`Deleted tag ${tagName}`, "success");
	return true;
}

export async function listRemotes(repoPath: string): Promise<RemoteName[]> {
	try {
		return await safeInvoke("list_remotes", { path: repoPath });
	} catch (e) {
		showToast(
			`Could not read the remotes, so the menu leaves them out. ${errorMessage(e, "The repository did not answer")}`,
			"error",
		);
		return [];
	}
}

export async function runTagAction(
	repoPath: string,
	tagName: TagName,
	action: TagAction,
	remoteState: RemoteState,
): Promise<boolean> {
	if (action.kind === "delete") return deleteTag(repoPath, tagName);

	const tag = { path: repoPath, remote: action.remote, tagName };
	if (action.kind === "push") {
		report(
			await onRemote(remoteState, "push_tag", tag),
			`Pushed tag ${tagName} to ${action.remote}`,
		);
		return false;
	}

	if (refusedWhileRunning(remoteState)) return false;
	try {
		const confirmed = await ask(
			`Delete tag '${forDisplay(tagName)}' from ${forDisplay(action.remote)}? This will remove it from the remote.`,
			{ title: "Delete Remote Tag", kind: "warning", okLabel: "Delete" },
		);
		if (!confirmed) return false;
	} catch (e) {
		reportErrorToast(e, "Failed to delete tag");
		return false;
	}
	report(
		await onRemote(remoteState, "delete_remote_tag", tag),
		`Deleted tag ${tagName} from ${action.remote}`,
	);
	return false;
}

export async function branchRemoteMenuGroup(
	repoPath: string,
	branch: BranchName,
	isHead: boolean,
	remoteState: RemoteState,
): Promise<MenuGroup> {
	if ((await listRemotes(repoPath)).length === 0) return [];

	const enabled = !remoteState.isRunning;
	if (!isHead)
		return [
			{
				text: `Push ${branch}`,
				enabled,
				action: () => pushBranch(repoPath, branch, remoteState),
			},
		];

	return [
		{
			text: "Pull",
			enabled,
			action: () => pullCheckedOut(remoteState, repoPath),
		},
		{
			text: "Push",
			enabled,
			action: () => pushCheckedOut(remoteState, repoPath),
		},
	];
}

export async function pushBranch(
	repoPath: string,
	branch: BranchName,
	remoteState: RemoteState,
): Promise<void> {
	const pushed = { path: repoPath, branch };
	let outcome = await onRemote(remoteState, "push_branch", pushed);
	if (
		!outcome.ok &&
		isTrunkError(outcome.error) &&
		outcome.error.code === "no_upstream"
	) {
		if (!(await agreesToPublish(outcome.error.message))) return;
		outcome = await onRemote(remoteState, "publish_branch", pushed);
	}
	report(outcome, `Pushed ${branch}`);
}

async function agreesToPublish(untracked: string): Promise<boolean> {
	try {
		return await ask(`${forDisplay(untracked)} Push it there and track it?`, {
			title: "Push Branch",
			kind: "info",
			okLabel: "Push and Track",
		});
	} catch (e) {
		reportErrorToast(e, "Failed to push branch");
		return false;
	}
}

type RemoteChange =
	| "push_tag"
	| "delete_remote_tag"
	| "push_branch"
	| "publish_branch";

type Outcome =
	| { readonly ok: true }
	| { readonly ok: false; readonly error: unknown };

async function onRemote<Change extends RemoteChange>(
	remoteState: RemoteState,
	command: Change,
	args: CommandArguments[Change],
): Promise<Outcome> {
	try {
		await whileRemoteRuns(remoteState, "push", () => safeInvoke(command, args));
		return { ok: true };
	} catch (error) {
		return { ok: false, error };
	}
}

function report(outcome: Outcome, done: string): void {
	if (outcome.ok) {
		showToast(done, "success");
		return;
	}
	showToast(
		isTrunkError(outcome.error)
			? remoteErrorMessage(outcome.error, "push")
			: errorMessage(outcome.error, "The remote did not answer"),
		"error",
	);
}

export async function renameBranch(
	repoPath: string,
	rename: { from: BranchName; to: string },
): Promise<boolean> {
	const oldName = rename.from;
	const newName = rename.to.trim();
	if (!newName || newName === oldName) return false;

	try {
		await safeInvoke("rename_branch", { path: repoPath, oldName, newName });
	} catch (e) {
		reportErrorToast(e, "Failed to rename branch");
		return false;
	}

	showToast(`Renamed branch to ${newName}`, "success");
	return true;
}
