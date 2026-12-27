import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { queryButton } from "../../__tests__/helpers/button-named.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	headline,
	holdTheirReview,
	NO_REVIEWS,
	newReviewButton,
	showReview,
} from "../../__tests__/helpers/review/empty-review.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import {
	commitThread,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import type { CommandError } from "../../lib/command-replies.js";
import ReviewPanel from "./ReviewPanel.svelte";

const NO_COMMENTS = "No comments in this review";
const OTHER = aReview({ id: aReviewId("OTHER001"), title: "Other review" });
const LOCKED: CommandError = { code: "store", message: "database is locked" };

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

describe(ReviewPanel, () => {
	describe("a repository without reviews", () => {
		beforeEach(async () => {
			host.holdsNoReview();
			await host.open();
		});

		it("says what a comment can be made on", () => {
			const ways = within(
				screen.getByRole("list", { name: "Ways to comment" }),
			).getAllByRole("listitem");

			expect(headline(NO_REVIEWS)).toBeInTheDocument();
			expect(ways.map((way) => way.textContent?.trim())).toEqual([
				"Comment on selected diff lines",
				"Note on a whole commit",
				"Comment on any tracked file",
			]);
		});

		it("says an agent reads a comment as soon as it is added", () => {
			expect(
				screen.getByText(
					/An agent reads each comment .* as soon as you add it/,
				),
			).toBeInTheDocument();
		});

		it("names no review and counts no threads", () => {
			expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
			expect(
				screen.queryByRole("list", { name: "Show threads by state" }),
			).toBeNull();
		});

		it("offers no threads to copy", () => {
			expect(queryButton(/^Copy/)).toBeNull();
		});

		it("starts one", async () => {
			await fireEvent.click(newReviewButton());

			expect(host.sent("create_review")).toEqual([{ path: "/repo" }]);
		});

		it("starts only one for a double click", async () => {
			await fireEvent.click(newReviewButton(), { detail: 1 });

			await fireEvent.click(newReviewButton(), { detail: 2 });

			expect(host.count("create_review")).toBe(1);
		});
	});

	describe("the active review without comments", () => {
		beforeEach(async () => {
			host.holds();
			await host.open();
		});

		it("says new comments land in it", () => {
			expect(headline("This review is active and empty")).toBeInTheDocument();
			expect(
				screen.getByText(
					/New comments you write anywhere in this repo land here/,
				),
			).toBeInTheDocument();
		});

		it("says when the agent reads them", () => {
			expect(
				screen.getByText(
					/The agent reads each comment as soon as you add it, or when you send the batch you hold it in/,
				),
			).toBeInTheDocument();
		});

		it("says nothing of a state or of the agent, which has nothing to read", () => {
			expect(screen.queryByTestId("state-pill")).toBeNull();
			expect(screen.queryByText("Not visible to the agent")).toBeNull();
		});

		it("counts no threads, and offers none to copy", () => {
			expect(
				screen.queryByRole("list", { name: "Show threads by state" }),
			).toBeNull();
			expect(queryButton(/^Copy/)).toBeNull();
		});
	});

	describe("another review without comments", () => {
		it("collects none until it is made active", async () => {
			await showReview(host, OTHER);

			expect(headline(NO_COMMENTS)).toBeInTheDocument();
			expect(
				screen.getByText(/Make it active to collect new comments here/),
			).toBeInTheDocument();
		});

		it("collects none until it is unarchived once it is archived", async () => {
			await showReview(host, { ...OTHER, archived: true });

			expect(
				screen.getByText(/Unarchive it to collect new comments here/),
			).toBeInTheDocument();
		});
	});

	it("says the next comment starts a review when none is active or shown", async () => {
		host.holds({
			reviews: [aReview({ archived: true })],
			activeReviewId: null,
		});

		await host.open();

		expect(headline("No review is active")).toBeInTheDocument();
		expect(
			screen.getByText(/Your next comment starts a new review/),
		).toBeInTheDocument();
	});

	describe("a picked review whose threads are not here yet", () => {
		beforeEach(async () => {
			host.holds({
				reviews: [aReview(), { ...OTHER, thread_count: 1 }],
				threads: [commitThread("old", "Old review note")],
				otherReviews: {
					[OTHER.id]: {
						threads: [commitThread("theirs", "read at last")],
						commits: [],
					},
				},
			});
			await host.open();
		});

		it("is being read, not empty", async () => {
			holdTheirReview(host);

			await host.pick(OTHER.id);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Reading this review…",
			);
			expect(headline(NO_COMMENTS)).toBeNull();
		});

		it("shows nothing of the review shown before it", async () => {
			holdTheirReview(host);

			await host.pick(OTHER.id);

			expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(
				OTHER.title,
			);
			expect(screen.queryByText("Old review note")).toBeNull();
			expect(
				screen.getByRole("button", { name: /^Copy \d+ Threads?$/ }),
			).toHaveAccessibleDescription("No threads shown to copy");
		});

		describe("because they could not be read", () => {
			beforeEach(async () => {
				host.refusesNext("read_review", LOCKED);
				await host.pick(OTHER.id);
			});

			it("says so, and is not empty", () => {
				expect(screen.getByRole("alert")).toHaveTextContent(
					"This review's threads could not be read.",
				);
				expect(headline(NO_COMMENTS)).toBeNull();
			});

			it("shows them once Retry reads them", async () => {
				await press("Retry");

				expect(screen.getByText("read at last")).toBeInTheDocument();
			});
		});
	});

	describe("a repository whose reviews are not here yet", () => {
		const READING = "Reading this repository's reviews…";
		const UNREAD = "This repository's review store could not be read.";

		beforeEach(() => host.holds());

		it("is being read, not without reviews", async () => {
			host.holdNextReply("read_reviews");

			await host.open();

			expect(screen.getByRole("status")).toHaveTextContent(READING);
			expect(headline(NO_REVIEWS)).toBeNull();
		});

		describe("because they could not be read", () => {
			beforeEach(async () => {
				host.store.refuseToRead(LOCKED);
				await host.open();
			});

			it("says so, and is not without reviews", () => {
				expect(screen.getByRole("alert")).toHaveTextContent(UNREAD);
				expect(headline(NO_REVIEWS)).toBeNull();
			});

			it("is being read once Retry asks again", async () => {
				host.holdNextReply("read_reviews");

				await press("Retry");

				expect(screen.getByRole("status")).toHaveTextContent(READING);
				expect(headline(NO_REVIEWS)).toBeNull();
			});
		});
	});
});
