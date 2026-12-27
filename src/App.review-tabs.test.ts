import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	pressCommandWith,
	REPO_A,
	REPO_B,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import {
	currentThread,
	reviewScroll,
} from "./__tests__/helpers/open-review-panel.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import { aReplyId, aThreadId } from "./__tests__/helpers/review-ids.js";
import { lineThread } from "./__tests__/helpers/review-panel-host.js";
import { doneReview, openReview } from "./__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "./__tests__/helpers/thread-builder.js";
import { aReply } from "./__tests__/helpers/thread-fixture.js";
import App from "./App.svelte";

describe(App, () => {
	describe("review across tabs", () => {
		let app: RestoredApp;

		beforeEach(async () => {
			app = RestoredApp.withTwoTabs();
			app.reviews.seed(REPO_A, openReview());
			app.reviews.seed(REPO_B, doneReview());
			app.start();
			await app.enterReviewOfCommits();
		});

		it("returns to the reply field after switching repositories by keyboard", async () => {
			const reply = screen.getByRole("textbox", { name: "Reply" });
			reply.focus();
			await fireEvent.input(reply, { target: { value: "unsent reply" } });
			await fireEvent.keyDown(reply, { key: "2", metaKey: true });
			await repliesShown();

			await pressCommandWith("1");

			expect(reply).toHaveFocus();
			expect(reply).toHaveValue("unsent reply");
		});

		it("leaves the focus outside the review on the first visit to a tab", async () => {
			const outside = screen.getByRole("button", { name: "New tab" });
			outside.focus();

			await pressCommandWith("2");
			await repliesShown();

			expect(outside).toHaveFocus();
		});

		it("leaves the focus outside the review on the next visit to a tab", async () => {
			const outside = screen.getByRole("button", { name: "New tab" });
			screen.getByRole("textbox", { name: "Reply" }).focus();
			await pressCommandWith("2");
			await repliesShown();
			outside.focus();

			await pressCommandWith("1");
			await repliesShown();

			expect(outside).toHaveFocus();
		});

		it("ends in both repositories when the user leaves it from the other tab", async () => {
			await app.showTab("B");
			await app.leaveReview();

			await app.showTab("A");

			expect(
				screen.queryByRole("region", { name: "Review threads" }),
			).toBeNull();
		});
	});

	describe("archived review after a visit to another tab", () => {
		beforeEach(async () => {
			const app = RestoredApp.withTwoTabs();
			const archived = doneReview([
				new ThreadBuilder({
					id: aThreadId("first"),
					commit_oid: "commit-1",
					text: "first note",
				}).build(),
				new ThreadBuilder({
					id: aThreadId("second"),
					commit_oid: "commit-1",
					text: "second note",
				}).build(),
				new ThreadBuilder({
					id: aThreadId("third"),
					commit_oid: "commit-1",
					text: "third note",
				}).build(),
			]);
			app.reviews.seed(REPO_A, openReview(), {
				...archived,
				review: { ...archived.review, archived: true },
			});
			app.reviews.seed(REPO_B, openReview());
			app.start();
			await app.enterReviewOfCommits();
			await fireEvent.click(screen.getByRole("button", { name: /^Archived/ }));
			await fireEvent.click(
				screen.getByRole("button", { name: "Show review review-done" }),
			);
			await screen.findByText("third note");
			await fireEvent.keyDown(window, { key: "j" });
			await fireEvent.keyDown(window, { key: "j" });
			reviewScroll().scrollTop = 500;
			await app.showTab("B");
			screen.getByRole("tab", { name: "A" }).focus();

			await app.showTab("A");
		});

		it("is scrolled where it was", () => {
			expect(reviewScroll().scrollTop).toBe(500);
		});

		it("stays listed under the open archive", () => {
			expect(screen.getByRole("button", { name: /^Archived/ })).toHaveAttribute(
				"aria-expanded",
				"true",
			);
		});

		it("has the focus on the thread it was on", () => {
			expect(currentThread()).toHaveTextContent("second note");
			expect(currentThread()).toHaveFocus();
		});

		it("goes on to the next thread from there", async () => {
			await fireEvent.keyDown(window, { key: "j" });

			expect(currentThread()).toHaveTextContent("third note");
		});
	});

	describe("review", () => {
		it("opens again on the thread the reader left it at", async () => {
			const app = RestoredApp.withOneTab();
			app.reviews.seed(REPO_A, openReview());
			app.start();
			await app.enterReviewOfCommits();
			await fireEvent.keyDown(window, { key: "j" });
			await app.leaveReview();

			await app.enterReviewOfCommits();

			expect(currentThread()).toHaveFocus();
		});

		it("comes back over the code a thread led to from its menu item", async () => {
			const app = RestoredApp.withOneTab();
			app.commits.seed(REPO_A, "commit-1", "src/main.ts");
			app.reviews.seed(
				REPO_A,
				openReview([lineThread("t1", "why this?", "commit-1")]),
			);
			app.start();
			await app.enterReviewOfCommits();
			await fireEvent.click(screen.getByRole("button", { name: /^Lines 10/ }));
			await screen.findByText(`HUNK ${REPO_A}`);

			await app.host.emit("review-toggle", null);

			expect(
				await screen.findByRole("region", { name: "Review threads" }),
			).toBeVisible();
		});

		it("stays as it was when its menu item is chosen under a dialog", async () => {
			const app = RestoredApp.withOneTab();
			app.reviews.seed(REPO_A, openReview());
			app.start();
			await app.enterReviewOfCommits();
			await fireEvent.keyDown(window, { key: ",", metaKey: true });
			await screen.findByRole("dialog", { name: "Settings" });

			await app.host.emit("review-toggle", null);
			await repliesShown();

			expect(
				screen.getByRole("region", { name: "Review threads" }),
			).toBeVisible();
		});

		it("drops unsaved note and reply text when its repository tab closes", async () => {
			const app = RestoredApp.withOneTab();
			app.savePreferences({ recent_repos: [{ name: "A", path: REPO_A }] });
			app.reviews.seed(
				REPO_A,
				openReview([
					new ThreadBuilder({
						text: "existing thread",
						commit_oid: "commit-1",
						replies: [
							aReply({ id: aReplyId("reply-1"), text: "existing reply" }),
						],
					}).build(),
				]),
			);
			app.start();
			await app.enterReviewOfCommits();
			await fireEvent.click(screen.getByRole("button", { name: "Add Note" }));
			const note = within(
				await screen.findByRole("group", { name: /^Note on / }),
			).getByRole("textbox");
			await fireEvent.input(note, { target: { value: "unsaved note" } });
			await fireEvent.input(screen.getByRole("textbox", { name: "Reply" }), {
				target: { value: "unsaved reply" },
			});

			await app.close("A");
			await fireEvent.click(
				await screen.findByRole("button", { name: /repo\/A/ }),
			);
			await screen.findByText("First commit");

			expect(
				screen
					.getAllByRole<HTMLTextAreaElement>("textbox")
					.map((box) => box.value),
			).not.toContain("unsaved note");
			expect(screen.getByRole("textbox", { name: "Reply" })).toHaveValue("");
		});
	});
});
