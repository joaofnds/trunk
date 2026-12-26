import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { UpdatingApp, updateIn } from "./__tests__/helpers/app/updating-app.js";
import { NO_UPDATES } from "./__tests__/helpers/no-updates.js";
import { press } from "./__tests__/helpers/press-button.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";
import type { CommandError } from "./lib/command-replies.js";

const UNREADABLE: CommandError = {
	code: "update_record",
	message: "Could not read the update record",
};

let app: UpdatingApp;
beforeEach(() => {
	app = UpdatingApp.withOneRepository();
});

describe(App, () => {
	describe("update readiness", () => {
		describe("while the repository on screen is opening", () => {
			it("does not verify startup", async () => {
				const opening = app.host.holdNextReply("open_repo");

				app.start();
				await opening.entered;
				await repliesShown();

				expect(app.host.count("updates_ready")).toBe(0);
			});

			it("verifies startup once that repository's draft is back", async () => {
				app.host.preferences.set("commit_drafts", {
					"/active": { subject: "restored draft", body: "restored body" },
				});
				const opening = app.host.holdNextReply("open_repo");
				app.start();
				await opening.entered;

				opening.release();
				await screen.findByDisplayValue("restored draft");
				await repliesShown();

				expect(app.host.count("updates_ready")).toBe(1);
			});
		});

		describe("at the first launch after an update", () => {
			const updated = updateIn("idle", {
				message: "Trunk was updated to 2.0.0",
			});

			it("says which version is running", async () => {
				const verifying = app.host.holdNextReply("updates_ready");
				app.start();
				await verifying.entered;
				await app.announce(updated);

				verifying.release(updated);
				await repliesShown();

				expect(app.panel()).toHaveTextContent("Trunk was updated to 2.0.0");
			});

			it("does not say it again when the window loads again", async () => {
				app.reports(updated);

				await app.launch();

				expect(app.openPanel()).toBeNull();
			});
		});

		describe("when a stored draft cannot be read", () => {
			const corrupt = { corrupt: true };
			beforeEach(async () => {
				app.host.preferences.set("update_review_composer:/active", corrupt);
				app.start();
				await screen.findByRole("region", { name: "Trunk updates" });
				await repliesShown();
			});

			it("does not verify startup", () => {
				expect(app.host.count("updates_ready")).toBe(0);
			});

			it("keeps the draft", () => {
				expect(app.savedPreference("update_review_composer:/active")).toEqual(
					corrupt,
				);
			});
		});

		describe.each([
			{
				step: "updates_status",
				retry: "Retry update status",
				reported: NO_UPDATES,
			},
			{
				step: "updates_ready",
				retry: "Retry startup verification",
				reported: updateIn("recovery"),
			},
		] as const)("when $step fails at startup", ({ step, retry, reported }) => {
			beforeEach(async () => {
				app.reports(reported);
				app.host.refusesNext(step, UNREADABLE);
				await app.launch();
			});

			it("says why", () => {
				expect(screen.getByRole("alert")).toHaveTextContent(UNREADABLE.message);
			});

			it("leaves another try to the user", () => {
				expect(app.host.count(step)).toBe(1);
			});

			it("offers a release to install by hand", () => {
				expect(
					screen.getByRole("link", { name: "Download a release" }),
				).toBeVisible();
			});

			it("clears the failure once a retry succeeds", async () => {
				await press(retry);

				expect(app.host.count(step)).toBe(2);
				expect(screen.queryByRole("alert")).toBeNull();
				expect(screen.queryByRole("button", { name: retry })).toBeNull();
			});

			it("offers another retry when the retry fails too", async () => {
				app.host.refusesNext(step, { ...UNREADABLE, message: "Still unread" });

				await press(retry);

				expect(screen.getByRole("alert")).toHaveTextContent("Still unread");
				expect(screen.getByRole("button", { name: retry })).toBeEnabled();
			});
		});
	});
});
