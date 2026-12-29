import { copyText } from "../clipboard.js";
import type { Review, ReviewId, ThreadId } from "../command-replies.js";
import {
	failureReport,
	reportErrorToast,
	showFailure,
} from "../error-report.js";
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
	} catch (error) {
		reportErrorToast(error, "Could not switch to the review");
	}
}

export async function startNewReview(
	repoPath: string,
	reviewComments: ReviewComments,
): Promise<void> {
	try {
		const id = await safeInvoke("create_review", { path: repoPath });
		await reviewComments.select(id);
	} catch (error) {
		reportErrorToast(error, "Could not create the review");
	}
}

export async function archiveReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("archive_review", { path: repoPath, reviewId });
	} catch (error) {
		reportErrorToast(error, "Could not archive the review");
	}
}

export async function unarchiveReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("unarchive_review", { path: repoPath, reviewId });
	} catch (error) {
		reportErrorToast(error, "Could not unarchive the review");
	}
}

export async function deleteReview(
	repoPath: string,
	reviewId: ReviewId,
): Promise<void> {
	try {
		await safeInvoke("delete_review", { path: repoPath, reviewId });
	} catch (error) {
		reportErrorToast(error, "Could not delete the review");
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
	} catch (error) {
		reportErrorToast(error, "Could not rename the review");
	}
}

export async function sendReview(
	repoPath: string,
	{ id, pending_count: held }: Pick<Review, "id" | "pending_count">,
): Promise<void> {
	try {
		await safeInvoke("send_review", { path: repoPath, reviewId: id });
		showToast(`Sent ${plural(held, "comment")}`, "success");
	} catch (error) {
		showFailure(failureReport("Could not send the review", error), error);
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
		await copyText(prompt, `${threads} as an agent prompt`);
	} catch (error) {
		showFailure(failureReport("Could not copy", error), error);
	}
}
