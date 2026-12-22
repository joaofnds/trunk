import type { OpenMessageEditor } from "./branch-menu.js";
import {
	CHECKOUT_CONFLICT_MESSAGE,
	checkedOutMessage,
	isCheckoutConflict,
	reportCheckoutFailure,
} from "./checkout.js";
import { copyText } from "./clipboard.js";
import { ask } from "./dialog.js";
import { forDisplay } from "./display-text.js";
import { reportErrorToast } from "./error-report.js";
import type { FormRequest } from "./form-request.js";
import { isTrunkError, safeInvoke } from "./invoke.js";
import { showToast } from "./toast.svelte.js";
import type { CommitDetail, Conclusion, GraphCommit } from "./types.js";

type Commit = Pick<GraphCommit, "oid" | "short_oid" | "summary">;

export type ResetMode = "soft" | "mixed" | "hard";

export async function checkOutCommit(
	path: string,
	{ oid, short_oid }: Commit,
): Promise<void> {
	const confirmed = await ask(
		"Checkout this commit in detached HEAD mode? You won't be on any branch. Create a branch afterward to save your work.",
		{ title: "Checkout Commit", kind: "warning", okLabel: "Checkout" },
	);
	if (!confirmed) return;

	try {
		await safeInvoke("checkout_commit", { path, oid });
		showToast(checkedOutMessage(short_oid), "success");
	} catch (e) {
		reportCheckoutFailure(e);
	}
}

/** Asks for the name of a branch to start at the commit and check out. */
export function newBranchForm(path: string, { oid }: Commit): FormRequest {
	return {
		title: "Create Branch",
		confirmLabel: "Create branch",
		fields: [{ key: "name", label: "Branch name", required: true }],
		onsubmit: async ({ name }) => {
			try {
				await safeInvoke("create_branch", { path, name, fromOid: oid });
				showToast(checkedOutMessage(name), "success");
			} catch (e) {
				if (isCheckoutConflict(e))
					showToast(CHECKOUT_CONFLICT_MESSAGE, "error");
				else reportErrorToast(e, "Failed to create branch");
			}
		},
	};
}

/** Asks for the name of a tag to put on the commit. */
export function newTagForm(path: string, { oid }: Commit): FormRequest {
	return {
		title: "Create Tag",
		confirmLabel: "Create tag",
		fields: [
			{ key: "name", label: "Tag name", required: true },
			{ key: "message", label: "Message (optional)", multiline: true },
		],
		onsubmit: async ({ name: tagName, message }) => {
			try {
				await safeInvoke("create_tag", { path, oid, tagName, message });
			} catch (e) {
				reportErrorToast(e, "Failed to create tag");
			}
		},
	};
}

export async function cherryPick(path: string, commit: Commit): Promise<void> {
	try {
		await safeInvoke("cherry_pick", { path, oid: commit.oid });
	} catch (e) {
		if (stoppedOnConflict(e)) return;
		if (isTrunkError(e) && e.code === "cherry_pick_empty")
			showToast(
				`HEAD already has the changes in ${named(commit)}, so there was nothing to cherry-pick.`,
				"success",
			);
		else reportErrorToast(e, "Cherry-pick failed.");
	}
}

/** Stages the revert, then commits it with the message the user leaves in the
 *  editor. A cancelled or empty message leaves the revert in progress. */
export async function revertCommit(
	path: string,
	commit: Commit,
	openMessageEditor: OpenMessageEditor | undefined,
): Promise<void> {
	try {
		const begun = await safeInvoke<{ message: string | null }>(
			"revert_commit_begin",
			{ path, oid: commit.oid },
		);
		const message = await openMessageEditor?.(
			begun.message ?? "",
			"Revert commit message",
		);
		if (message == null) return;

		const conclusion = await safeInvoke<Conclusion>("revert_continue", {
			path,
			message,
		});
		if (conclusion === "skipped")
			showToast(
				"Nothing was left to commit, so the revert ended without a commit.",
				"success",
			);
	} catch (e) {
		if (stoppedOnConflict(e)) return;
		if (isTrunkError(e) && e.code === "revert_empty")
			showToast(
				`HEAD already undoes the changes in ${named(commit)}, so there was nothing to revert.`,
				"success",
			);
		else reportErrorToast(e, "Revert failed.");
	}
}

/** Whether an operation stopped in progress on a conflict, as a conflicted merge
 *  does. The banner and the conflicted files carry it from there, so it is no
 *  error to report. */
function stoppedOnConflict(e: unknown): boolean {
	return isTrunkError(e) && e.code === "conflict_state";
}

function named({ short_oid, summary }: Commit): string {
	return `${short_oid} "${summary}"`;
}

/** Moves the branch checked out, or HEAD while it is detached, to the commit. */
export async function resetTo(
	path: string,
	{ oid, short_oid, summary }: Commit,
	{ mode, head }: { mode: ResetMode; head: string | undefined },
): Promise<void> {
	const moving = head === undefined ? "HEAD" : forDisplay(head);
	const outcomes: Record<ResetMode, string> = {
		soft: `Soft reset keeps your files as they are. The difference from ${short_oid} shows as staged, and unstaged changes stay unstaged.`,
		mixed: "Mixed reset keeps every change, unstaged.",
		hard: `Hard reset discards your uncommitted changes to tracked files and deletes new files you staged but never committed. Neither can be recovered. Untracked files stay. It leaves ${moving} with only the history of ${short_oid}.`,
	};
	const confirmed = await ask(
		[
			`Reset ${moving} to ${short_oid} "${forDisplay(summary)}"?`,
			"",
			outcomes[mode],
		],
		{
			title: `Reset (${mode})`,
			kind: mode === "hard" ? "warning" : "info",
			okLabel: "Reset",
		},
	);
	if (!confirmed) return;

	try {
		await safeInvoke("reset_to_commit", { path, oid, mode });
	} catch (e) {
		reportErrorToast(e, "Reset failed.");
	}
}

export async function fastForwardTo(
	path: string,
	targetOid: string,
): Promise<void> {
	try {
		await safeInvoke("fast_forward_to", { path, targetOid });
	} catch (e) {
		reportErrorToast(e, "Fast-forward failed");
	}
}

export async function copyMessage(
	path: string,
	{ oid, summary }: Commit,
): Promise<void> {
	try {
		const { message } = await safeInvoke<CommitDetail>("get_commit_detail", {
			path,
			oid,
		});
		await copyText(message.trimEnd(), summary);
	} catch (e) {
		reportErrorToast(e, "Could not copy the message.");
	}
}
