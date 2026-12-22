import { errorMessage } from "./error-report.js";
import { safeInvoke } from "./invoke.js";
import type { ReviewCommentsManager } from "./review-comments.svelte.js";
import { showToast } from "./toast.svelte.js";

// What the reviews list and the shown review's header both do to a review. A
// failure lands in a toast, since neither surface has a place to show one.

export async function activateReview(
	repoPath: string,
	reviewId: string,
): Promise<void> {
	try {
		await safeInvoke("set_active_review", { path: repoPath, reviewId });
	} catch (e) {
		showToast(errorMessage(e, "Failed to switch review"), "error");
	}
}

export async function startNewReview(
	repoPath: string,
	reviewComments: ReviewCommentsManager,
): Promise<void> {
	try {
		const id = await safeInvoke("create_review", {
			path: repoPath,
			title: null,
		});
		await reviewComments.select(id);
	} catch (e) {
		showToast(errorMessage(e, "Failed to create review"), "error");
	}
}

export async function archiveReview(
	repoPath: string,
	reviewId: string,
): Promise<void> {
	try {
		await safeInvoke("archive_review", { path: repoPath, reviewId });
	} catch (e) {
		showToast(errorMessage(e, "Failed to archive review"), "error");
	}
}

export async function unarchiveReview(
	repoPath: string,
	reviewId: string,
): Promise<void> {
	try {
		await safeInvoke("unarchive_review", { path: repoPath, reviewId });
	} catch (e) {
		showToast(errorMessage(e, "Failed to unarchive review"), "error");
	}
}

// A blank title keeps the one the review has.
export async function renameReview(
	repoPath: string,
	reviewId: string,
	typed: string,
): Promise<void> {
	const title = typed.trim();
	if (title.length === 0) return;
	try {
		await safeInvoke("rename_review", { path: repoPath, reviewId, title });
	} catch (e) {
		showToast(errorMessage(e, "Failed to rename review"), "error");
	}
}

/** Hands the comments held in a review to the agent. */
export async function sendReview(
	repoPath: string,
	reviewId: string,
): Promise<void> {
	try {
		await safeInvoke("send_review", { path: repoPath, reviewId });
		showToast(`${reviewId} sent`, "success");
	} catch (e) {
		const reason = errorMessage(e, "unknown error");
		showToast(`Failed to send review: ${reason}`, "error");
	}
}
