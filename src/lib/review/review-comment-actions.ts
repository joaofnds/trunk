import type { Delivery } from "../command-arguments.js";
import type {
	Anchor,
	Draft,
	ReplyId,
	ThreadId,
	ThreadState,
} from "../command-replies.js";
import { ask } from "../dialog.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";

// The backend answers each of these writes with `reviews-changed`, so no caller
// refetches the threads. Adding a thread creates the active review when the repository
// has none.

async function reportRefusal(
	action: () => Promise<void>,
	fallback: string,
): Promise<boolean> {
	try {
		await action();
		return true;
	} catch (e) {
		reportErrorToast(e, fallback);
		return false;
	}
}

export async function deleteThread(
	repoPath: string,
	threadId: ThreadId,
): Promise<void> {
	await reportRefusal(
		() => safeInvoke("delete_thread", { path: repoPath, id: threadId }),
		"Failed to delete comment",
	);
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
		"Add comment failed",
	);
}

export interface CurrentFileLines {
	readonly filePath: string;
	readonly startLine: number;
	readonly endLine: number;
}

/** The backend reads the code itself, since a block sent from here could
 *  disagree with the file. */
export function addCurrentFileThread(
	repoPath: string,
	thread: NewThread & CurrentFileLines,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("add_current_file_thread", { path: repoPath, ...thread }),
		"Add comment failed",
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
		"Failed to add note",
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
		"Failed to add reply",
	);
}

export function editThread(
	repoPath: string,
	threadId: ThreadId,
	text: string,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("edit_thread", { path: repoPath, id: threadId, text }),
		"Failed to edit comment",
	);
}

export function editReply(
	repoPath: string,
	replyId: ReplyId,
	text: string,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("edit_reply", { path: repoPath, id: replyId, text }),
		"Failed to edit reply",
	);
}

export async function deleteReply(
	repoPath: string,
	replyId: ReplyId,
): Promise<void> {
	await reportRefusal(
		() => safeInvoke("delete_reply", { path: repoPath, id: replyId }),
		"Failed to delete reply",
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
		"Failed to change thread state",
	);
}

/// The draft has no review foreign key, so it survives a crash without stranding a
/// review, and a cancelled composer has to clear it.
export async function saveDraft(
	repoPath: string,
	draft: {
		readonly text: string;
		readonly anchor: Anchor;
		readonly wholeFile: boolean;
	},
): Promise<void> {
	await reportRefusal(
		() => safeInvoke("save_draft", { path: repoPath, ...draft }),
		"Save draft failed",
	);
}

export function getDraft(repoPath: string): Promise<Draft | null> {
	return safeInvoke("get_draft", { path: repoPath });
}

export async function deleteDraft(repoPath: string): Promise<void> {
	await reportRefusal(
		() => safeInvoke("delete_draft", { path: repoPath }),
		"Discard draft failed",
	);
}

export async function askToDiscardComment(): Promise<boolean> {
	return ask("Discard your unsaved comment?", {
		title: "Discard Comment",
		kind: "warning",
		okLabel: "Discard",
	});
}
