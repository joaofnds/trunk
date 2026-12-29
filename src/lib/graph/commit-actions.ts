import { copyText } from "../clipboard.js";
import type { ResetMode } from "../command-arguments.js";
import type { GraphCommit } from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { reportErrorToast } from "../error-report.js";
import { type FormRequest, typedInto } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import type { OpenMessageEditor } from "../message-editor.js";
import { createBranch } from "../refs/checkout.js";
import { refusedName } from "../refs/refused-name.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";

type Commit = Pick<GraphCommit, "oid" | "short_oid" | "summary">;

export function newBranchForm(path: string, commit: Commit): FormRequest {
	return {
		title: "Create Branch",
		commit,
		confirmLabel: "Create Branch",
		fields: [{ key: "name", label: "Branch name", required: true }],
		onsubmit: async (values) => {
			const outcome = await createBranch(path, {
				name: typedInto(values, "name"),
				fromOid: commit.oid,
			});

			return typeof outcome === "string" ? null : outcome;
		},
	};
}

export function newTagForm(path: string, commit: Commit): FormRequest {
	return {
		title: "Create Tag",
		commit,
		confirmLabel: "Create Tag",
		fields: [
			{ key: "name", label: "Tag name", required: true },
			{ key: "message", label: "Message (optional)", multiline: true },
		],
		onsubmit: async (values) => {
			try {
				await safeInvoke("create_tag", {
					path,
					oid: commit.oid,
					tagName: typedInto(values, "name"),
					message: typedInto(values, "message"),
				});
				return null;
			} catch (error) {
				const refusal = refusedName(error);
				if (refusal === null) {
					reportErrorToast(error, "Could not create the tag");
				}

				return refusal;
			}
		},
	};
}

/** A pick that stopped on a conflict needs no word here, nor does a revert below, since
 *  the banner and the conflicted files carry it from there. */
export async function cherryPick(path: string, commit: Commit): Promise<void> {
	try {
		await safeInvoke("cherry_pick", { path, oid: commit.oid });
	} catch (error) {
		if (error instanceof TrunkError && error.code === "cherry_pick_empty") {
			showToast(
				`HEAD already has the changes in ${named(commit)}, so there was nothing to cherry-pick.`,
				"success",
			);
		} else {
			reportErrorToast(error, "Could not cherry-pick the commit");
		}
	}
}

/** A cancelled or empty message leaves the revert in progress. */
export async function revertCommit(
	path: string,
	commit: Commit,
	openMessageEditor: OpenMessageEditor,
): Promise<void> {
	try {
		const begun = await safeInvoke("revert_commit_begin", {
			path,
			oid: commit.oid,
		});
		if (begun.kind === "stopped") return;

		const message = await openMessageEditor({
			title: "Revert Commit Message",
			message: begun.message ?? "",
		});
		if (message == null) return;

		const conclusion = await safeInvoke("revert_continue", {
			path,
			message,
		});
		if (conclusion.kind === "skipped") {
			showToast(
				"Nothing was left to commit, so the revert ended without a commit.",
				"success",
			);
		}
	} catch (error) {
		if (error instanceof TrunkError && error.code === "revert_empty") {
			showToast(
				`HEAD already undoes the changes in ${named(commit)}, so there was nothing to revert.`,
				"success",
			);
		} else {
			reportErrorToast(error, "Could not revert the commit");
		}
	}
}

function named({ short_oid, summary }: Commit): string {
	return `${short_oid} "${summary}"`;
}

export async function resetTo(
	path: string,
	{ oid, short_oid, summary }: Commit,
	{ mode, head }: { mode: ResetMode; head: string | null },
): Promise<void> {
	const moving = head === null ? "HEAD" : forDisplay(head);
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
	} catch (error) {
		reportErrorToast(error, "Could not reset the branch");
	}
}

export async function fastForwardTo(
	path: string,
	{ targetOid }: { readonly targetOid: string },
): Promise<void> {
	try {
		await safeInvoke("fast_forward_to", { path, targetOid });
	} catch (error) {
		reportErrorToast(error, "Could not fast-forward the branch");
	}
}

export async function copyMessage(
	path: string,
	{ oid, summary }: Commit,
): Promise<void> {
	try {
		const detail = await safeInvoke("get_commit_detail", {
			path,
			oid,
		});
		await copyText(detail.message.trimEnd(), summary);
	} catch (error) {
		reportErrorToast(error, "Could not copy the message");
	}
}
