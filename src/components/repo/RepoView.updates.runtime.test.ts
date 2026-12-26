import { setImmediate } from "node:timers/promises";
import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { UpdateRepositoryHarness } from "../../__tests__/helpers/repo/update-repository-harness.js";
import {
	openReview,
	StoredReviews,
} from "../../__tests__/helpers/stored-reviews.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import { setUpdateFrozen } from "../../lib/update-freeze.js";
import RepoView from "./RepoView.svelte";

let harness: UpdateRepositoryHarness;
beforeEach(() => {
	stubVirtualListLayout({ viewportHeight: 300 });
	harness = new UpdateRepositoryHarness();
});

describe(RepoView, () => {
	describe("update preparation", () => {
		it("flushes the latest commit and comment and restores their context after remount", async () => {
			const view = await harness.open();
			await harness.writeDrafts();

			await harness.preparation.install("2.0.0");

			expect(harness.installed).toEqual(["2.0.0"]);
			expect(harness.host.draft?.text).toBe("latest review comment");
			expect(harness.host.preferences.get("commit_drafts")).toEqual({
				"/repo": {
					subject: "latest commit summary",
					body: "latest commit body",
				},
			});
			view.unmount();
			setUpdateFrozen(false);
			harness.mount();

			expect(
				await screen.findByPlaceholderText(
					"Leave a comment… Markdown supported",
				),
			).toHaveValue("latest review comment");
			expect(await screen.findByText("review this line")).toBeVisible();
			await fireEvent.click(screen.getByLabelText("Close diff"));
			expect(await screen.findByTestId("commit-form-subject")).toHaveValue(
				"latest commit summary",
			);
			expect(screen.getByRole("textbox", { name: "Description" })).toHaveValue(
				"latest commit body",
			);
		});
		it("restores a comment begun with no review into the one that began since", async () => {
			const view = await harness.open();
			await harness.writeDrafts();
			await harness.preparation.install("2.0.0");
			view.unmount();
			setUpdateFrozen(false);
			new StoredReviews(harness.host).seed("/repo", openReview());

			harness.mount();

			expect(
				await screen.findByPlaceholderText(
					"Leave a comment… Markdown supported",
				),
			).toHaveValue("latest review comment");
		});
		it("aborts without installing when the acknowledged comment save fails", async () => {
			await harness.open();
			await harness.writeDrafts();
			harness.host.failSave = true;

			await expect(harness.preparation.install("2.0.0")).rejects.toThrow();

			expect(harness.installed).toEqual([]);
			expect(harness.aborted).toEqual(["restart-permit"]);
			expect(
				screen.getByPlaceholderText("Leave a comment… Markdown supported"),
			).toHaveValue("latest review comment");
		});
		it("reports startup recovery only after supported drafts finish loading", async () => {
			const pending = harness.host.holdPreference("prefs_get", "commit_drafts");
			harness.mount();
			await pending.entered;
			await setImmediate();
			await tick();
			expect(harness.tab.recovery).toBeNull();

			pending.release();

			await waitFor(() =>
				expect(harness.tab.recovery).toEqual({ error: null }),
			);
		});
		it.each(["commit_drafts", "update_review_composer:/repo"])(
			"reports a failed %s restoration instead of startup readiness",
			async (key) => {
				harness.host.failPreference = key;
				harness.mount();

				await waitFor(() =>
					expect(harness.tab.recovery).toEqual({ error: expect.any(String) }),
				);
				await expect(harness.preparation.install("2.0.0")).rejects.toThrow();
				expect(harness.installed).toEqual([]);
			},
		);
	});
});
