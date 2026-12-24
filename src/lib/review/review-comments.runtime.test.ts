import { waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { ReviewComments } from "./review-comments.svelte.js";

let host: RepositoryReadHost;
let manager: ReviewComments;
let clock: FakeScheduler;
let reviews: StoredReviews;

beforeEach(async () => {
	host = new RepositoryReadHost();
	host.install();
	clock = new FakeScheduler();
	reviews = new StoredReviews(host);
	reviews.seed("/repo", {
		review: aReview({ title: "before" }),
		threads: [],
		commits: [],
	});
	host.seedResponse("refresh_thread_staleness", 0);
	manager = new ReviewComments("/repo", clock);
	await waitFor(() => expect(manager.activeReview?.title).toBe("before"));
});
afterEach(() => {
	manager.destroy();
	host.dispose();
});

it("updates review projections after a completed command without either timer", async () => {
	const stale = host.holdNextReply("refresh_thread_staleness");
	await host.emitRepoChanged({
		repo: "/repo",
		paths: [],
		command_completed: true,
	});
	await stale.entered;
	reviews.seed("/repo", {
		review: aReview({ title: "after" }),
		threads: [],
		commits: [],
	});
	stale.release(0);

	await waitFor(() => expect(manager.activeReview?.title).toBe("after"));
});

it("catches up a busy staleness read before projecting the completed command", async () => {
	const first = host.holdNextReply("refresh_thread_staleness");
	const second = host.holdNextReply("refresh_thread_staleness");
	await host.emitRepoChanged({
		repo: "/repo",
		paths: [],
		command_completed: true,
	});
	await first.entered;
	await host.emitRepoChanged({
		repo: "/repo",
		paths: [],
		command_completed: true,
	});
	first.release(0);
	await second.entered;
	reviews.seed("/repo", {
		review: aReview({ title: "latest" }),
		threads: [],
		commits: [],
	});
	second.release(0);

	await waitFor(() => expect(manager.activeReview?.title).toBe("latest"));
});
