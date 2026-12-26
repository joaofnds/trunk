import type { Thread } from "../../../lib/command-replies.js";
import { CommitReviewBuilder } from "../commit-review-builder.js";
import { openReviewComments } from "../open-review-comments.js";
import { repliesShown } from "../replies-shown.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { aReview } from "../review-fixture.js";
import { ShownCommitDetail } from "../shown-commit-detail.js";
import { StoredReviews } from "../stored-reviews.js";

export async function reviewHolding(
	host: RepositoryReadHost,
	...threads: readonly Thread[]
) {
	new StoredReviews(host).seed("/repo", {
		review: aReview(),
		threads,
		commits: [],
	});
	const comments = openReviewComments();
	await repliesShown();

	return new CommitReviewBuilder({ comments }).build();
}

export async function showNotes(
	host: RepositoryReadHost,
	...threads: readonly Thread[]
) {
	await ShownCommitDetail.show({
		review: await reviewHolding(host, ...threads),
	});
}
