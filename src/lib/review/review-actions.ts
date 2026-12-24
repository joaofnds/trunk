import { copyText } from "../clipboard.js";
import type { ReviewId, ThreadId } from "../command-replies.js";
import { errorMessage, reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { plural } from "../plural.js";
import { showToast } from "../toast.svelte.js";
import type { ReviewComments } from "./review-comments.svelte.js";

export async function activateReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("set_active_review", { path: repoPath, reviewId });
	} catch (e) {
		reportErrorToast(e, "Failed to switch review");
	}
}

export async function startNewReview(
	repoPath: string,
	reviewComments: ReviewComments,
): Promise<void> {
	try {
		const id = await safeInvoke("create_review", {
			path: repoPath,
			title: null,
		});
		await reviewComments.select(id);
	} catch (e) {
		reportErrorToast(e, "Failed to create review");
	}
}

export async function archiveReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("archive_review", { path: repoPath, reviewId });
	} catch (e) {
		reportErrorToast(e, "Failed to archive review");
	}
}

export async function unarchiveReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("unarchive_review", { path: repoPath, reviewId });
	} catch (e) {
		reportErrorToast(e, "Failed to unarchive review");
	}
}

export async function deleteReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("delete_review", { path: repoPath, reviewId });
	} catch (e) {
		reportErrorToast(e, "Failed to delete review");
	}
}

export async function renameReview(
	repoPath: string,
	reviewId: ReviewId,
	typed: string,
): Promise<void> {
	const title = typed.trim();
	if (title.length === 0) return;
	try {
		await safeInvoke("rename_review", { path: repoPath, reviewId, title });
	} catch (e) {
		reportErrorToast(e, "Failed to rename review");
	}
}

export async function sendReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("send_review", { path: repoPath, reviewId });
		showToast(`${reviewId} sent`, "success");
	} catch (e) {
		const reason = errorMessage(e, "unknown error");
		showToast(`Failed to send review: ${reason}`, "error");
	}
}

export async function copyThreads(
	repoPath: string,
	reviewId: ReviewId,
	threadIds: readonly ThreadId[],
): Promise<void> {
	const threads = plural(threadIds.length, "thread");
	try {
		const prompt = await safeInvoke("generate_review_doc", {
			path: repoPath,
			reviewId,
			threadIds,
		});
		await copyText(prompt, `${threads} from ${reviewId} as an agent prompt`);
	} catch (e) {
		showToast(`Failed to copy: ${errorMessage(e, "unknown error")}`, "error");
	}
}
