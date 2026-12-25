import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type { Scheduler } from "../../lib/scheduler.js";

export function openReviewComments(
	path = "/repo",
	scheduler: Scheduler = new FakeScheduler(),
): ReviewComments {
	const comments = new ReviewComments(path, scheduler);
	onTestFinished(() => comments.destroy());

	return comments;
}
