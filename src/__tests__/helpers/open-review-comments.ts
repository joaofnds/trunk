import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type { Scheduler } from "../../lib/scheduler.js";

/** The reviews of the repository at `path`, followed until the test ends. */
export function openReviewComments(
	path = "/repo",
	scheduler: Scheduler = new FakeScheduler(),
): ReviewComments {
	const comments = new ReviewComments(path, scheduler);
	onTestFinished(() => comments.destroy());

	return comments;
}
