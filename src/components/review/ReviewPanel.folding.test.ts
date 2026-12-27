import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { foldButton } from "../../__tests__/helpers/review/commit-fold.js";
import {
	focusedThread,
	press,
} from "../../__tests__/helpers/review/review-panel-keys.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import {
	COMMIT_B,
	commitThread,
	done,
	lineThread,
	ONE_ON_MAIN,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import ReviewPanel from "./ReviewPanel.svelte";

const ON_LINES = lineThread("a1", "on the first");
const NOTE = commitThread("a2", "a note on the first");
const ON_SECOND = lineThread("b1", "on the second", COMMIT_B);

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

describe(ReviewPanel, () => {
	describe("folding", () => {
		beforeEach(async () => {
			host.holds({ threads: [ON_LINES, NOTE, ON_SECOND] });
			await host.open();
		});

		it("puts a commit's threads and notes away, and no other commit's", async () => {
			await fireEvent.click(foldButton("Collapse commit"));

			expect(screen.getByText(ON_LINES.text)).not.toBeVisible();
			expect(screen.getByText(NOTE.text)).not.toBeVisible();
			expect(screen.getByText(ON_SECOND.text)).toBeVisible();
		});

		it("is undone from the commit's bar", async () => {
			await fireEvent.click(foldButton("Collapse commit"));

			await fireEvent.click(foldButton("Expand commit"));

			expect(screen.getByText(ON_LINES.text)).toBeVisible();
		});

		it("puts a file's threads away and leaves its commit's notes", async () => {
			await fireEvent.click(foldButton("Collapse file"));

			expect(screen.getByText(ON_LINES.text)).not.toBeVisible();
			expect(screen.getByText(NOTE.text)).toBeVisible();
		});

		it("keeps J from the threads it put away", async () => {
			await fireEvent.click(foldButton("Collapse commit"));

			await press("j");

			expect(focusedThread()).toHaveTextContent(ON_SECOND.text);
		});
	});

	describe("folding in a review the user comes back to", () => {
		const OTHER = aReview({ id: aReviewId("OTHER001") });
		const THEIRS = commitThread("b2", "a note in the other review");

		beforeEach(async () => {
			host.holds({
				reviews: [aReview(), OTHER],
				threads: [NOTE],
				otherReviews: {
					[OTHER.id]: { threads: [THEIRS], commits: ONE_ON_MAIN },
				},
			});
			await host.open();
		});

		it("leaves the same commit open in the other", async () => {
			await fireEvent.click(foldButton("Collapse commit"));

			await host.pick(OTHER.id);

			expect(screen.getByText(THEIRS.text)).toBeVisible();
		});

		it("is kept for a commit", async () => {
			await fireEvent.click(foldButton("Collapse commit"));
			await host.pick(OTHER.id);

			await host.pick(aReview().id);

			expect(screen.getByText(NOTE.text)).not.toBeVisible();
		});

		it("is kept for a thread", async () => {
			await fireEvent.click(foldButton("Collapse thread"));
			await host.pick(OTHER.id);

			await host.pick(aReview().id);

			expect(foldButton("Expand thread")).toHaveAttribute(
				"aria-expanded",
				"false",
			);
		});
	});

	describe("a commit whose threads are settled", () => {
		it("starts folded", async () => {
			host.holdsOnMain(done(ON_LINES), {
				...NOTE,
				state: "dismissed",
				allowed_transitions: ["open"],
			});

			await host.open();

			expect(foldButton("Expand commit")).toHaveAttribute(
				"aria-expanded",
				"false",
			);
			expect(screen.getByText(NOTE.text)).not.toBeVisible();
		});

		it("starts open while one of them still needs the user, its settled file folded", async () => {
			host.holdsOnMain(done(ON_LINES), NOTE);

			await host.open();

			expect(screen.getByText(NOTE.text)).toBeVisible();
			expect(foldButton("Expand file")).toHaveAttribute(
				"aria-expanded",
				"false",
			);
		});

		it("unfolds from its bar", async () => {
			host.holdsOnMain(done(NOTE));
			await host.open();

			await fireEvent.click(foldButton("Expand commit"));

			expect(screen.getByText(NOTE.text)).toBeVisible();
		});

		it("stays open when the last one settles in front of the reader", async () => {
			host.holdsOnMain(NOTE);
			await host.open();

			host.holdsOnMain(done(NOTE));
			await host.refresh();

			expect(foldButton("Collapse commit")).toHaveAttribute(
				"aria-expanded",
				"true",
			);
		});

		it("unfolds when one of them reopens", async () => {
			host.holdsOnMain(done(NOTE));
			await host.open();

			host.holdsOnMain(NOTE);
			await host.refresh();

			expect(screen.getByText(NOTE.text)).toBeVisible();
		});
	});
});
