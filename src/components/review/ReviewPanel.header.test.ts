import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { queryButton } from "../../__tests__/helpers/button-named.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	panelHeader,
	panelTitle,
	showReviewWithThreads,
	THREADS,
} from "../../__tests__/helpers/review/panel-header.js";
import {
	aReview,
	FIXTURE_REVIEW_ID,
} from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import { ReviewPanelHost } from "../../__tests__/helpers/review-panel-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import ReviewPanel from "./ReviewPanel.svelte";

const OTHER = aReview({
	id: aReviewId("OTHERRV1"),
	title: "Other review",
	visible_to_agent: true,
	thread_count: THREADS.length,
});

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

describe(ReviewPanel, () => {
	describe("the header of a review", () => {
		it("names it by title, id and state", async () => {
			host.holds({
				threads: THREADS,
				reviews: [
					aReview({
						title: "Watcher review",
						state: "open",
						thread_count: THREADS.length,
					}),
				],
			});

			await host.open();

			expect(panelTitle()).toHaveTextContent("Watcher review");
			expect(panelHeader()).toHaveTextContent(FIXTURE_REVIEW_ID);
			expect(panelHeader()).toHaveTextContent("Open");
		});

		it("says its id once when an older default title holds it too", async () => {
			host.holds({
				threads: THREADS,
				reviews: [
					aReview({ title: `Review 2026-08-12 · ${FIXTURE_REVIEW_ID}` }),
				],
			});

			await host.open();

			expect(panelTitle()).toHaveTextContent(/^Review 2026-08-12$/);
			expect(screen.getByText("2026-08-12")).toHaveClass("whitespace-nowrap");
		});

		it("says it is active and not visible to the agent yet", async () => {
			host.holds({ threads: THREADS });

			await host.open();

			expect(panelHeader()).toHaveTextContent("Active");
			expect(panelHeader()).toHaveTextContent("Not visible to the agent");
			expect(queryButton("Make Active")).toBeNull();
		});
	});

	describe("renaming a review from its title", () => {
		let field: HTMLInputElement;

		beforeEach(async () => {
			host.holds({ threads: THREADS });
			await host.open();
			await fireEvent.click(
				screen.getByRole("button", { name: aReview().title }),
			);
			await repliesShown();
			field = screen.getByRole("textbox", { name: "Review title" });
		});

		it("selects the whole title in a focused field, ready to type over", () => {
			expect(field).toHaveFocus();
			expect(field).toHaveValue(aReview().title);
			expect([field.selectionStart, field.selectionEnd]).toEqual([
				0,
				aReview().title.length,
			]);
		});

		it("saves the new title on Enter", async () => {
			await fireEvent.input(field, { target: { value: "Renamed" } });

			await fireEvent.keyDown(field, { key: "Enter" });
			await repliesShown();

			expect(host.sent("rename_review")).toEqual([
				{ path: "/repo", reviewId: FIXTURE_REVIEW_ID, title: "Renamed" },
			]);
		});

		it("keeps the title on Escape", async () => {
			await fireEvent.input(field, { target: { value: "Renamed" } });

			await fireEvent.keyDown(field, { key: "Escape" });
			await repliesShown();

			expect(host.commands).not.toContain("rename_review");
			expect(field).not.toBeInTheDocument();
		});
	});

	describe("the header of a review that is not the active one", () => {
		beforeEach(() => showReviewWithThreads(host, OTHER));

		it("says the agent sees it", () => {
			expect(panelHeader()).toHaveTextContent("Visible to the agent");
		});

		it("copies its id from its badge", async () => {
			await press(OTHER.id);

			expect(host.clipboard.text).toBe(OTHER.id);
			expect(toastsShown()).toEqual([
				{ message: `Copied ${OTHER.id}`, kind: "success" },
			]);
		});

		it("offers nothing to send while it holds no batch", () => {
			expect(queryButton(/^Send/)).toBeNull();
		});

		it.each([
			{ action: "Archive", command: "archive_review" as const },
			{ action: "Make Active", command: "set_active_review" as const },
		])("changes it with $action", async ({ action, command }) => {
			await fireEvent.click(screen.getByRole("button", { name: action }));
			await repliesShown();

			expect(host.sent(command)).toEqual([
				{ path: "/repo", reviewId: OTHER.id },
			]);
		});
	});

	describe("the header of an archived review", () => {
		const ARCHIVED = { ...OTHER, archived: true, visible_to_agent: false };

		it("says it is archived, and offers only to unarchive it", async () => {
			await showReviewWithThreads(host, ARCHIVED);

			expect(panelHeader()).toHaveTextContent("Archived");
			expect(queryButton("Unarchive")).toBeInTheDocument();
			expect(queryButton("Make Active")).toBeNull();
			expect(queryButton("Archive")).toBeNull();
		});

		it("says the agent cannot see it", async () => {
			await showReviewWithThreads(host, ARCHIVED);

			expect(panelHeader()).toHaveTextContent("Not visible to the agent");
		});

		it("unarchives it", async () => {
			await showReviewWithThreads(host, ARCHIVED);

			await fireEvent.click(screen.getByRole("button", { name: "Unarchive" }));
			await repliesShown();

			expect(host.sent("unarchive_review")).toEqual([
				{ path: "/repo", reviewId: OTHER.id },
			]);
		});

		it("says what it sends waits until it is unarchived", async () => {
			await showReviewWithThreads(host, { ...ARCHIVED, pending_count: 1 });

			await fireEvent.click(screen.getByRole("button", { name: "Send 1" }));
			await repliesShown();

			expect(
				screen.getByRole("dialog", { name: `Send ${OTHER.id}?` }),
			).toHaveTextContent(
				"The agent will be able to read and reply to 1 held comment once the review is unarchived. Nothing is deleted.",
			);
		});
	});
});
