import { setImmediate } from "node:timers/promises";
import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import { UpdateRepositoryHarness } from "../../__tests__/helpers/update-repository-harness.js";
import { setUpdateFrozen } from "../../lib/updates/updates-lifecycle.js";

let harness: UpdateRepositoryHarness;
beforeEach(() => {
	installDomPolyfills({ viewportHeight: 300 });
	harness = new UpdateRepositoryHarness();
});
afterEach(() => {
	harness.dispose();
	restoreDomPolyfills();
});

describe("RepoView update preparation", () => {
	it("flushes the latest commit and comment and restores their context after remount", async () => {
		const view = await harness.open();
		await harness.writeDrafts();

		await harness.preparation.install("2.0.0");

		expect(harness.installed).toEqual(["2.0.0"]);
		expect(harness.host.draft?.text).toBe("latest review comment");
		expect(harness.host.preferences.get("commit_drafts")).toEqual({
			"/repo": { subject: "latest commit summary", body: "latest commit body" },
		});
		view.unmount();
		setUpdateFrozen(false);
		harness.mount();

		expect(
			await screen.findByPlaceholderText("Leave a comment… Markdown supported"),
		).toHaveValue("latest review comment");
		expect(await screen.findByText("review this line")).toBeVisible();
		await fireEvent.click(screen.getByLabelText("Close diff"));
		expect(await screen.findByTestId("commit-form-subject")).toHaveValue(
			"latest commit summary",
		);
		expect(screen.getByPlaceholderText("Description (optional)")).toHaveValue(
			"latest commit body",
		);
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
		harness.host.install();
		const pending = harness.host.holdPreference("prefs_get", "commit_drafts");
		harness.mount();
		await pending.entered;
		await setImmediate();
		await tick();
		expect(harness.recovered).toEqual([]);

		pending.release();
		await screen.findByTestId("commit-form-subject");
		await setImmediate();
		await tick();

		expect(await harness.recovery).toBeNull();
		expect(harness.recovered).toEqual([null]);
	});
	it.each(["commit_drafts", "update_review_composer:/repo"])(
		"reports a failed %s restoration instead of startup readiness",
		async (key) => {
			harness.host.install();
			harness.host.failPreference = key;
			harness.mount();

			const error = await harness.recovery;

			expect(error).toEqual(expect.any(String));
			await expect(harness.preparation.install("2.0.0")).rejects.toThrow();
			expect(harness.installed).toEqual([]);
		},
	);
});
