import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	type OpenedRepository,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import {
	doneReview,
	openReview,
	reviewsRead,
	StoredReviews,
} from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { writeIn } from "../../__tests__/helpers/write-in.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import RepoView from "./RepoView.svelte";

const NOTE = "note on the first commit";

describe(RepoView, () => {
	describe("commit notes", () => {
		let host: RepoViewHost;
		let reviews: StoredReviews;

		beforeEach(() => {
			host = RepoViewHost.untilTestEnds();
			reviews = new StoredReviews(host);
		});

		describe("already written", () => {
			beforeEach(() => {
				reviews.seed(
					"/repo",
					openReview([
						new ThreadBuilder({ text: NOTE, commit_oid: "first" }).build(),
					]),
				);
			});

			it("show on their commit", async () => {
				await host.openRepository();

				await host.selectCommit("first");

				expect(await screen.findByText(NOTE)).toBeVisible();
			});

			it("are hidden by the thread filter outside review mode too", async () => {
				const view = await host.openRepository();
				view.windowReview.threadFilter = { states: ["done"], stale: true };

				await host.selectCommit("first");

				expect(await screen.findByText(NOTE)).not.toBeVisible();
			});

			it("keep a reply apart from the one begun in the review panel", async () => {
				const view = await host.openRepository();
				await host.selectCommit("first");
				await screen.findByText(NOTE);
				await writeIn("Reply", "half a reply");

				await view.setReviewing(true);

				const threads = await screen.findByRole("region", {
					name: "Review threads",
				});
				expect(await within(threads).findByLabelText("Reply")).toHaveValue("");
			});
		});

		describe("being written", () => {
			const begunIn = openReview([]);
			const another = doneReview([]);
			let view: OpenedRepository;

			beforeEach(async () => {
				reviews.seed("/repo", begunIn, another);
				view = await host.openRepository();
				await host.selectCommit("first");
				await repliesShown();
				await press("Add Note");
				await writeIn("Comment", "half a note");
			});

			it("are kept for their own commit while another is shown", async () => {
				await host.selectCommit("second");
				await repliesShown();
				expect(screen.queryByLabelText("Comment")).toBeNull();

				await host.selectCommit("first");
				await repliesShown();

				expect(screen.getByLabelText("Comment")).toHaveValue("half a note");
			});

			it("stay in their editor until they show on the commit", async () => {
				const written = openReview([
					new ThreadBuilder({
						text: "half a note",
						commit_oid: "first",
					}).build(),
				]);
				host.accepts("add_commit_thread");
				const read = host.holdNextReply("read_reviews");

				await press("Add Note");
				await repliesShown();
				expect(screen.getByLabelText("Comment")).toHaveValue("half a note");
				read.release(reviewsRead([written]));
				await repliesShown();

				expect(screen.queryByLabelText("Comment")).toBeNull();
				expect(screen.getByText("half a note")).toBeVisible();
			});

			it("stay in the review they were begun in", async () => {
				await reviews.activate("/repo", another.review.id);
				view.scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
				await repliesShown();
				expect(screen.queryByLabelText("Comment")).toBeNull();

				await reviews.activate("/repo", begunIn.review.id);
				view.scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
				await repliesShown();

				expect(screen.getByLabelText("Comment")).toHaveValue("half a note");
			});
		});
	});
});
