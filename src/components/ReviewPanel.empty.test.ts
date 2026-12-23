import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import {
	aReview,
	FIXTURE_REVIEW_ID,
} from "../__tests__/helpers/review-fixture.js";
import {
	commitThread,
	ReviewPanelHost,
} from "../__tests__/helpers/review-panel-host.js";
import type { Review } from "../lib/command-replies.js";
import type { ReviewReadState } from "../lib/review-comments.svelte.js";

const NO_REVIEWS = "No reviews in this repository";
const NO_COMMENTS = "No comments in this review";
const OTHER = aReview({ id: "OTHER001", title: "Other review" });

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

function headline(name: string): HTMLElement | null {
	return screen.queryByRole("heading", { name });
}

describe("a repository without reviews", () => {
	beforeEach(async () => {
		host.holdsNoReview();
		await host.open();
	});

	function newReview(): HTMLElement {
		return within(screen.getByRole("region", { name: NO_REVIEWS })).getByRole(
			"button",
			{ name: "New review" },
		);
	}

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
			screen.getByText(/An agent reads each comment .* as soon as you add it/),
		).toBeInTheDocument();
	});

	it("names no review and counts no threads", () => {
		expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
		expect(
			screen.queryByRole("list", { name: "Show threads by state" }),
		).toBeNull();
	});

	it("starts one", async () => {
		await fireEvent.click(newReview());

		expect(host.sent("create_review")).toEqual([
			{ path: "/repo", title: null },
		]);
	});

	it("starts only one for a double click", async () => {
		await fireEvent.click(newReview(), { detail: 1 });

		await fireEvent.click(newReview(), { detail: 2 });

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

	it("counts no threads", () => {
		expect(
			screen.queryByRole("list", { name: "Show threads by state" }),
		).toBeNull();
	});
});

describe("another review without comments", () => {
	async function show(review: Review): Promise<void> {
		host.holds({ reviews: [aReview(), review] });
		await host.open();
		await host.show(review.id);
	}

	it("collects none until it is made active", async () => {
		await show(OTHER);

		expect(headline(NO_COMMENTS)).toBeInTheDocument();
		expect(
			screen.getByText(/Make it active to collect new comments here/),
		).toBeInTheDocument();
	});

	it("collects none until it is unarchived once it is archived", async () => {
		await show({ ...OTHER, archived: true });

		expect(
			screen.getByText(/Unarchive it to collect new comments here/),
		).toBeInTheDocument();
	});
});

it("says the next comment starts a review when none is active or shown", async () => {
	host.holds({ reviews: [aReview({ archived: true })], activeReviewId: null });

	await host.open();

	expect(headline("No review is active")).toBeInTheDocument();
	expect(
		screen.getByText(/Your next comment starts a new review/),
	).toBeInTheDocument();
});

describe("a review whose threads are not here yet", () => {
	async function showOther(readState: ReviewReadState): Promise<void> {
		host.holds({ reviews: [aReview(), OTHER] });
		host.comments.seed({ shownReadState: readState });
		await host.open();
		await host.show(OTHER.id);
	}

	it("is being read, not empty", async () => {
		await showOther("pending");

		expect(screen.getByRole("status")).toHaveTextContent(
			"Reading this review…",
		);
		expect(headline(NO_COMMENTS)).toBeNull();
	});

	it("could not be read, and is not empty", async () => {
		await showOther("failed");

		expect(screen.getByRole("alert")).toHaveTextContent(
			"This review's threads could not be read.",
		);
		expect(headline(NO_COMMENTS)).toBeNull();
	});

	it("shows them once Retry reads them", async () => {
		await showOther("failed");
		host.comments.seed({
			shownReadState: "ready",
			otherReviews: {
				[OTHER.id]: {
					threads: [commitThread("theirs", "read at last")],
					commits: [],
				},
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
		await repliesShown();

		expect(screen.getByText("read at last")).toBeInTheDocument();
	});

	it("shows nothing of the review shown before it", async () => {
		host.holds({ threads: [commitThread("old", "Old review note")] });
		await host.open();
		host.comments.seed({ shownReadState: "pending" });

		await host.show(OTHER.id);

		expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
		expect(screen.queryByText("Old review note")).toBeNull();
		expect(
			screen.getByRole("button", { name: /^Copy \d+ (?:shown )?threads?$/ }),
		).toBeDisabled();
	});
});

describe.each([
	{ known: "nothing", activeReviewId: null },
	{ known: "only the active review", activeReviewId: FIXTURE_REVIEW_ID },
])("reviews not here yet while $known is known", ({ activeReviewId }) => {
	async function open(readState: ReviewReadState): Promise<void> {
		host.holds({ commits: [], reviews: [], activeReviewId });
		host.comments.seed({ shownReadState: readState });
		await host.comments.refresh();
		await host.open();
	}

	it("are being read, not absent", async () => {
		await open("pending");

		expect(screen.getByRole("status")).toHaveTextContent(
			"Reading this repository's reviews…",
		);
		expect(headline(NO_REVIEWS)).toBeNull();
	});

	it("could not be read, and are not absent", async () => {
		await open("failed");

		expect(screen.getByRole("alert")).toHaveTextContent(
			"This repository's review store could not be read.",
		);
		expect(headline(NO_REVIEWS)).toBeNull();
	});
});
