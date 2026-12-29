import type { Delivery } from "../command-arguments.js";
import type {
	Anchor,
	Draft,
	ReplyId,
	ThreadId,
	ThreadState,
} from "../command-replies.js";
import { ask } from "../dialog.js";
import { type CouldNot, reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { ReviewComposerTarget } from "./composer-target.js";

// The backend answers each of these writes with `reviews-changed`, so no caller
// refetches the threads. A `DraftText` waits for them to show before it closes. Adding a
// thread creates the active review when the repository has none.

async function reportRefusal(
	action: () => Promise<void>,
	fallback: CouldNot,
): Promise<boolean> {
	try {
		await action();
		return true;
	} catch (error) {
		reportErrorToast(error, fallback);
		return false;
	}
}

export async function deleteThread(
	repoPath: string,
	threadId: ThreadId,
): Promise<void> {
	await reportRefusal(
		() => safeInvoke("delete_thread", { path: repoPath, id: threadId }),
		"Could not delete the comment",
	);
}

/** The working tree and the index are snapshotted only as the comment is submitted, so
 *  opening one is instant and cancelling it leaves nothing. */
export async function commitToCommentOn(
	repoPath: string,
	target: ReviewComposerTarget,
): Promise<string | null> {
	if (target.kind === "commit") return target.commitOid;

	const kind = target.kind === "staged" ? "index" : "workdir";
	try {
		return await safeInvoke("ensure_review_snapshot", { path: repoPath, kind });
	} catch (error) {
		reportErrorToast(error, "Could not save a copy of the changes");
		return null;
	}
}

interface NewThread {
	readonly text: string;
	readonly delivery: Delivery;
	readonly wholeFile: boolean;
}

export function addThread(
	repoPath: string,
	thread: NewThread & {
		readonly anchor: Anchor;
		readonly cachedExcerpt: string;
	},
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("add_thread", { path: repoPath, ...thread }),
		"Could not add the comment",
	);
}

/** The backend reads the code itself, since a block sent from here could
 *  disagree with the file. */
export function addCurrentFileThread(
	repoPath: string,
	thread: NewThread & {
		readonly filePath: string;
		readonly startLine: number;
		readonly endLine: number;
	},
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("add_current_file_thread", { path: repoPath, ...thread }),
		"Could not add the comment",
	);
}

export function addCommitThread(
	repoPath: string,
	{ commitOid, text }: { readonly commitOid: string; readonly text: string },
	delivery: Delivery,
): Promise<boolean> {
	return reportRefusal(
		() =>
			safeInvoke("add_commit_thread", {
				path: repoPath,
				commitOid,
				text,
				delivery,
			}),
		"Could not add the note",
	);
}

export function addReply(
	repoPath: string,
	threadId: ThreadId,
	text: string,
	delivery: Delivery,
): Promise<boolean> {
	return reportRefusal(
		() =>
			safeInvoke("add_reply", {
				path: repoPath,
				threadId,
				text,
				delivery,
			}),
		"Could not add the reply",
	);
}

export function editThread(
	repoPath: string,
	threadId: ThreadId,
	text: string,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("edit_thread", { path: repoPath, id: threadId, text }),
		"Could not edit the comment",
	);
}

export function editReply(
	repoPath: string,
	replyId: ReplyId,
	text: string,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("edit_reply", { path: repoPath, id: replyId, text }),
		"Could not edit the reply",
	);
}

export async function deleteReply(
	repoPath: string,
	replyId: ReplyId,
): Promise<void> {
	const agreed = await ask("Delete this reply? This cannot be undone.", {
		title: "Delete Reply",
		kind: "warning",
		okLabel: "Delete",
	});
	if (!agreed) return;

	await reportRefusal(
		() => safeInvoke("delete_reply", { path: repoPath, id: replyId }),
		"Could not delete the reply",
	);
}

export async function setThreadState(
	repoPath: string,
	threadId: ThreadId,
	next: ThreadState,
): Promise<void> {
	await reportRefusal(
		() =>
			safeInvoke("set_thread_state", { path: repoPath, id: threadId, next }),
		"Could not change the thread's state",
	);
}

/// The draft has no review foreign key, so it survives a crash without stranding a
/// review, and a cancelled composer has to clear it.
export async function saveDraft(repoPath: string, draft: Draft): Promise<void> {
	await reportRefusal(
		() => safeInvoke("save_draft", { path: repoPath, draft }),
		"Could not save the draft",
	);
}

export function getDraft(repoPath: string): Promise<Draft | null> {
	return safeInvoke("get_draft", { path: repoPath });
}

export async function deleteDraft(repoPath: string): Promise<void> {
	await reportRefusal(
		() => safeInvoke("delete_draft", { path: repoPath }),
		"Could not discard the draft",
	);
}

export async function askToDiscardComment(): Promise<boolean> {
	return ask("Discard your unsaved comment?", {
		title: "Discard Comment",
		kind: "warning",
		okLabel: "Discard",
	});
}
