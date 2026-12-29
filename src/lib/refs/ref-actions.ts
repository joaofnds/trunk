import type { CommandArguments, TagName } from "../command-arguments.js";
import type {
	BranchName,
	CommandReplies,
	Pushed,
	RemoteName,
} from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import {
	type CouldNot,
	errorMessage,
	reasonOf,
	reportErrorToast,
	showFailure,
} from "../error-report.js";
import type { FieldRefusal } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import type { MenuGroup } from "../native-menu.js";
import { remoteErrorMessage } from "../remote/remote-error.js";
import type { RemoteState } from "../remote/remote-state.svelte.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import { refusedName } from "./refused-name.js";
import type { TagAction } from "./tag-menu.js";

export async function deleteRemoteBranch(
	repoPath: string,
	{ branchName }: { readonly branchName: string },
	remoteState: RemoteState,
): Promise<void> {
	if (remoteState.refusesAnother()) return;

	try {
		const confirmed = await ask(
			`Delete remote branch '${forDisplay(branchName)}'? This will remove it from the remote.`,
			{ title: "Delete Remote Branch", kind: "warning", okLabel: "Delete" },
		);
		if (!confirmed) return;
	} catch (error) {
		reportErrorToast(error, "Could not delete the remote branch");
		return;
	}

	const branch = { path: repoPath, branchName };
	const deleted = await onRemote(remoteState, "delete_remote_branch", branch);
	report(deleted, {
		done: `Deleted remote branch ${branchName}`,
		failed: `Could not delete ${branchName}`,
	});
}

export async function deleteTag(
	repoPath: string,
	tagName: TagName,
): Promise<void> {
	try {
		const confirmed = await ask(
			`Delete tag '${forDisplay(tagName)}'? This cannot be undone.`,
			{ title: "Delete Tag", kind: "warning", okLabel: "Delete" },
		);
		if (!confirmed) return;

		await safeInvoke("delete_tag", { path: repoPath, tagName });
	} catch (error) {
		reportErrorToast(error, "Could not delete the tag");
		return;
	}

	showToast(`Deleted tag ${tagName}`, "success");
}

export async function listRemotes(
	repoPath: string,
): Promise<readonly RemoteName[]> {
	try {
		return await safeInvoke("list_remotes", { path: repoPath });
	} catch (error) {
		showFailure(
			`Could not read the remotes, so the menu leaves them out. ${reasonOf(error, "The repository did not answer")}`,
			error,
		);
		return [];
	}
}

export async function runTagAction(
	repoPath: string,
	tagName: TagName,
	action: TagAction,
	remoteState: RemoteState,
): Promise<void> {
	if (action.kind === "delete") return deleteTag(repoPath, tagName);

	const tag = { path: repoPath, remote: action.remote, tagName };
	if (action.kind === "push") {
		const pushed = await onRemote(remoteState, "push_tag", tag);
		report(pushed, {
			done: sentNothing(pushed)
				? `${action.remote} already has tag ${tagName}`
				: `Pushed tag ${tagName} to ${action.remote}`,
			failed: `Could not push tag ${tagName}`,
		});
		return;
	}

	if (remoteState.refusesAnother()) return;

	try {
		const confirmed = await ask(
			`Delete tag '${forDisplay(tagName)}' from ${forDisplay(action.remote)}? This will remove it from the remote.`,
			{ title: "Delete Remote Tag", kind: "warning", okLabel: "Delete" },
		);
		if (!confirmed) return;
	} catch (error) {
		reportErrorToast(error, "Could not delete the tag");
		return;
	}

	const deleted = await onRemote(remoteState, "delete_remote_tag", tag);
	report(deleted, {
		done: `Deleted tag ${tagName} from ${action.remote}`,
		failed: `Could not delete tag ${tagName} from ${action.remote}`,
	});
}

export async function branchRemoteMenuGroup(
	repoPath: string,
	branch: BranchName,
	isHead: boolean,
	remoteState: RemoteState,
): Promise<MenuGroup> {
	const remotes = await listRemotes(repoPath);
	if (remotes.length === 0) return [];

	const enabled = remoteState.running === null;
	if (!isHead) {
		return [
			{
				text: `Push ${branch}`,
				enabled,
				action: () => pushBranch(repoPath, branch, remoteState),
			},
		];
	}

	return [
		{
			text: "Pull",
			enabled,
			action: () => remoteState.pull(repoPath),
		},
		{
			text: "Push",
			enabled,
			action: () => remoteState.push(repoPath),
		},
	];
}

export async function pushBranch(
	repoPath: string,
	branch: BranchName,
	remoteState: RemoteState,
): Promise<void> {
	const source = { path: repoPath, branch };
	const done = `Pushed ${branch}`;
	const failed: CouldNot = `Could not push ${branch}`;

	const pushed = await onRemote(remoteState, "push_branch", source);
	if (
		!pushed.ok &&
		pushed.error instanceof TrunkError &&
		pushed.error.code === "no_upstream"
	) {
		const agreed = await agreesToPublish(pushed.error.message);
		if (!agreed) return;

		const published = await onRemote(remoteState, "publish_branch", source);
		report(published, { done, failed });
		return;
	}

	report(pushed, {
		done: sentNothing(pushed) ? `Nothing to push from ${branch}` : done,
		failed,
	});
}

async function agreesToPublish(untracked: string): Promise<boolean> {
	try {
		return await ask(`${forDisplay(untracked)} Push it there and track it?`, {
			title: "Push Branch",
			kind: "info",
			okLabel: "Push and Track",
		});
	} catch (error) {
		reportErrorToast(error, "Could not push the branch");
		return false;
	}
}

type RemoteChange =
	| "delete_remote_branch"
	| "push_tag"
	| "delete_remote_tag"
	| "push_branch"
	| "publish_branch";

type Outcome<Reply> =
	| { readonly ok: true; readonly reply: Reply }
	| { readonly ok: false; readonly error: unknown };

async function onRemote<Change extends RemoteChange>(
	remoteState: RemoteState,
	command: Change,
	args: CommandArguments[Change],
): Promise<Outcome<CommandReplies[Change]>> {
	try {
		const reply = await remoteState.runAs("push", () =>
			safeInvoke(command, args),
		);
		return { ok: true, reply };
	} catch (error) {
		return { ok: false, error };
	}
}

function sentNothing(pushed: Outcome<Pushed>): boolean {
	return pushed.ok && pushed.reply === "nothing";
}

function report<Reply>(
	outcome: Outcome<Reply>,
	{ done, failed }: { readonly done: string; readonly failed: CouldNot },
): void {
	if (outcome.ok) {
		showToast(done, "success");
		return;
	}

	showFailure(
		outcome.error instanceof TrunkError
			? remoteErrorMessage(outcome.error, failed)
			: errorMessage(outcome.error, failed),
		outcome.error,
	);
}

export async function renameBranch(
	repoPath: string,
	rename: { from: BranchName; to: string },
): Promise<FieldRefusal | null> {
	const oldName = rename.from;
	const newName = rename.to.trim();
	if (!newName || newName === oldName) return null;

	try {
		await safeInvoke("rename_branch", { path: repoPath, oldName, newName });
	} catch (error) {
		const refusal = refusedName(error);
		if (refusal === null) {
			reportErrorToast(error, "Could not rename the branch");
		}

		return refusal;
	}

	showToast(`Renamed branch to ${newName}`, "success");

	return null;
}
