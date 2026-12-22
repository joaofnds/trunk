import type { Anchor, Draft, ThreadState } from "./command-replies.js";
import { ask } from "./dialog.js";
import { reportErrorToast } from "./error-report.js";
import { safeInvoke } from "./invoke.js";
import type { Delivery } from "./types.js";

// Thin wrappers over the review IPC commands so every inline host (diff views,
// commit-detail) shares one source of the exact command names + arg shapes:
//   edit_thread        { path, id, text }
//   delete_thread      { path, id }
//   add_commit_thread  { path, commitOid, text, delivery }
//   add_reply          { path, threadId, text, delivery }
//   edit_reply         { path, id, text }
//   delete_reply       { path, id }
//   set_thread_state   { path, id, next }
// All seven emit `reviews-changed`, so callers do NOT refetch manually — the
// rune's listener round-trips the update. `add_commit_thread` creates the active
// review when the repo has none, so no caller has to establish one first.

export function deleteThread(
	repoPath: string,
	commentId: string,
): Promise<void> {
	return safeInvoke("delete_thread", { path: repoPath, id: commentId });
}

export function addCommitThread(
	repoPath: string,
	commitOid: string,
	text: string,
	delivery: Delivery,
): Promise<void> {
	return safeInvoke("add_commit_thread", {
		path: repoPath,
		commitOid,
		text,
		delivery,
	});
}

// Unlike the wrappers above, these five catch their own refusal instead of
// rethrowing: their callers are bare arrow functions at five call sites
// (ReviewPanel, CommitDetail, and the three diff hosts), none of which await
// or catch the promise. A store failure, an agent-text edit, or an illegal
// state transition would otherwise be an unhandled rejection the user
// never sees.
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

export function addReply(
	repoPath: string,
	threadId: string,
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
	commentId: string,
	text: string,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("edit_thread", { path: repoPath, id: commentId, text }),
		"Failed to edit comment",
	);
}

export function editReply(
	repoPath: string,
	replyId: string,
	text: string,
): Promise<boolean> {
	return reportRefusal(
		() => safeInvoke("edit_reply", { path: repoPath, id: replyId, text }),
		"Failed to edit reply",
	);
}

export async function deleteReply(
	repoPath: string,
	replyId: string,
): Promise<void> {
	await reportRefusal(
		() => safeInvoke("delete_reply", { path: repoPath, id: replyId }),
		"Failed to delete reply",
	);
}

export async function setThreadState(
	repoPath: string,
	id: string,
	next: ThreadState,
): Promise<void> {
	await reportRefusal(
		() => safeInvoke("set_thread_state", { path: repoPath, id, next }),
		"Failed to change thread state",
	);
}

/// The draft the composer autosaves into. It has no review foreign key, so it
/// survives a crash without stranding a review — and a cancelled composer has
/// to clear it, or the next open reopens with text the user abandoned.
export function saveDraft(
	repoPath: string,
	text: string,
	anchor: Anchor | null,
	wholeFile: boolean,
): Promise<void> {
	return safeInvoke("save_draft", { path: repoPath, text, anchor, wholeFile });
}

export function getDraft(repoPath: string): Promise<Draft | null> {
	return safeInvoke("get_draft", { path: repoPath });
}

/** Asks whether to throw away the comment being written. */
export async function askToDiscardComment(): Promise<boolean> {
	return ask("Discard your unsaved comment?", {
		title: "Discard Comment",
		kind: "warning",
		okLabel: "Discard",
	});
}

export function deleteDraft(repoPath: string): Promise<void> {
	return safeInvoke("delete_draft", { path: repoPath });
}
