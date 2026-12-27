import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { ReviewingReader } from "../../__tests__/helpers/repo/reviewing-reader.js";
import { commitRow } from "../../__tests__/helpers/repo-view-host.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import { setUpdateFrozen } from "../../lib/update-freeze.js";
import RepoView from "./RepoView.svelte";

let reader: ReviewingReader;

beforeEach(async () => {
	runOnPlatform("MacIntel");
	reader = await ReviewingReader.start();
});

describe(RepoView, () => {
	describe("going back from a commit the review led to", () => {
		it("shows the review again on the mouse's back button", async () => {
			await reader.followCommit();
			const reviewingOverGraph = reader.onReview;

			await reader.pressMouse("back");

			expect(reviewingOverGraph).toBe(false);
			expect(reader.onReview).toBe(true);
		});

		it("shows the review again on Cmd+[", async () => {
			await reader.followCommit();

			await reader.pressKey("back");

			expect(reader.onReview).toBe(true);
		});

		it("finds the threads scrolled to where they were left", async () => {
			await screen.findByRole("article");
			reader.threads.scrollTop = 120;
			await reader.followCommit();

			await reader.pressMouse("back");

			expect(reader.threads.scrollTop).toBe(120);
		});

		it("scrolls no thread into view", async () => {
			await reader.openCode();
			await reader.pressMouse("back");
			await reader.followCommit();
			const revealed = recordReveals();

			await reader.pressMouse("back");

			expect(revealed).toEqual([]);
		});

		it("finds a thread folded as it was left", async () => {
			await press("Collapse thread");
			await reader.followCommit();

			await reader.pressMouse("back");

			expect(
				screen.getByRole("button", { name: "Expand thread" }),
			).toBeVisible();
		});

		it("stays on the review when the commit answers late over an open diff", async () => {
			await reader.toggleReview(false);
			await reader.host.openFileOf("second");
			await reader.toggleReview(true);
			const first = await reader.host.pending("first", () =>
				reader.followCommit(),
			);
			await reader.pressMouse("back");

			await first.arrives();

			expect(reader.onReview).toBe(true);
		});

		it("leaves the file opened from the review behind for the graph", async () => {
			await reader.openCode();
			await reader.pressMouse("back");

			await reader.followCommit();

			expect(screen.queryByText("first file content")).not.toBeInTheDocument();
		});

		it("does nothing once the reader closed the review", async () => {
			await reader.followCommit();
			await reader.toggleReview(true);
			await reader.toggleReview(false);

			await reader.pressMouse("back");

			expect(reader.onReview).toBe(false);
		});

		it("does nothing once the reader closed the review in another tab", async () => {
			await reader.followCommit();
			await reader.toggleReview(true);
			await reader.toggleReviewInAnotherTab(false);

			await reader.pressMouse("back");

			expect(reader.onReview).toBe(false);
		});

		it("starts on the panel again once the review opened in another tab", async () => {
			await reader.openCode();
			await reader.toggleReviewInAnotherTab(false);

			await reader.toggleReviewInAnotherTab(true);

			expect(reader.onReview).toBe(true);
		});
	});

	describe("going forward from the review", () => {
		it("shows the commit again on the mouse's forward button", async () => {
			await reader.followCommit();
			await reader.pressMouse("back");

			await reader.pressMouse("forward");

			expect(reader.onReview).toBe(false);
			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		});

		it("shows the commit again on Cmd+]", async () => {
			await reader.followCommit();
			await reader.pressKey("back");

			await reader.pressKey("forward");

			expect(reader.onReview).toBe(false);
		});

		it("leaves the way back open", async () => {
			await reader.followCommit();
			await reader.pressMouse("back");
			await reader.pressMouse("forward");

			await reader.pressMouse("back");

			expect(reader.onReview).toBe(true);
		});

		it("does nothing before the reader went back", async () => {
			await reader.pressMouse("forward");

			expect(reader.onReview).toBe(true);
		});

		it("does nothing once the reader left the review and opened it again", async () => {
			await reader.followCommit();
			await reader.pressMouse("back");
			await reader.toggleReview(false);
			await reader.toggleReview(true);

			await reader.pressMouse("forward");

			expect(reader.onReview).toBe(true);
		});
	});

	describe("a thread's code opened from the review", () => {
		beforeEach(() => reader.openCode());

		it("gives way to the review on the mouse's back button", async () => {
			const reviewingOverCode = reader.onReview;

			await reader.pressMouse("back");

			expect(reviewingOverCode).toBe(false);
			expect(reader.onReview).toBe(true);
		});

		it("stays under the mouse's back button while an update restarts Trunk", async () => {
			setUpdateFrozen(true);
			onTestFinished(() => setUpdateFrozen(false));

			await reader.pressMouse("back");

			expect(reader.onReview).toBe(false);
		});

		it("finds its thread brought into view on the way back", async () => {
			const revealed = recordReveals();

			await reader.pressMouse("back");

			expect(revealed).toEqual([within(reader.threads).getByRole("article")]);
		});

		it("comes back on the mouse's forward button", async () => {
			await reader.pressMouse("back");

			await reader.pressMouse("forward");

			expect(reader.onReview).toBe(false);
			expect(screen.getByText("first file content")).toBeVisible();
		});
	});
});
