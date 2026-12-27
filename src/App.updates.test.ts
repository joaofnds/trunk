import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { UpdatingApp, updateIn } from "./__tests__/helpers/app/updating-app.js";
import { changedFile } from "./__tests__/helpers/changed-file.js";
import { makeFile } from "./__tests__/helpers/factories.js";
import { NO_UPDATES } from "./__tests__/helpers/no-updates.js";
import { press } from "./__tests__/helpers/press-button.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("updates", () => {
		it.each(["manual", "idle", "checking"] as const)(
			"shows no update button in %s state",
			async (phase) => {
				const app = UpdatingApp.withOneRepository();
				app.reports({ ...NO_UPDATES, phase });

				await app.launch();

				expect(
					screen.queryByRole("button", { name: /Check.*updates/ }),
				).toBeNull();
			},
		);

		it("shows no message from a check it makes by itself", async () => {
			const app = UpdatingApp.withOneRepository();
			const idle = updateIn("idle", { version: null });
			app.reports(idle);
			app.host.seedResponse("updates_check", {
				...idle,
				message: "Trunk is up to date",
			});
			await app.launch();

			await app.untilFirstCheck();

			expect(app.host.count("updates_check")).toBe(1);
			expect(app.openPanel()).toBeNull();
		});

		it("opens no panel when a download finishes", async () => {
			const app = UpdatingApp.withOneRepository();
			await app.launch();

			await app.announce(updateIn("ready"));

			expect(app.openPanel()).toBeNull();
			expect(
				screen.getByRole("button", { name: "Restart to update to 2.0.0" }),
			).toBeEnabled();
		});

		it("stops a download from its panel", async () => {
			const app = UpdatingApp.withOneRepository();
			app.reports(updateIn("downloading"));
			app.host.seedResponse("updates_cancel", updateIn("available"));
			await app.launch();
			await app.checkFromMenu();

			await press("Cancel Download");
			await repliesShown();

			expect(app.host.count("updates_cancel")).toBe(1);
			expect(
				within(app.panel()).getByRole("button", { name: "Download 2.0.0" }),
			).toBeEnabled();
		});

		it("says why a download could not be stopped", async () => {
			const app = UpdatingApp.withOneRepository();
			app.reports(updateIn("downloading"));
			app.host.refuses("updates_cancel", {
				code: "io_error",
				message: "The download is already saved",
			});
			await app.launch();
			await app.checkFromMenu();

			await press("Cancel Download");
			await repliesShown();

			expect(within(app.panel()).getByRole("alert")).toHaveTextContent(
				"The download is already saved",
			);
		});

		it("downloads the update with no repository open", async () => {
			const app = UpdatingApp.withoutRepository();
			app.reports(updateIn("available"));
			app.host.seedResponse("updates_download", updateIn("ready"));
			app.start();
			await repliesShown();

			await press("Download update 2.0.0");

			expect(app.host.sent("updates_download")).toEqual([{ version: "2.0.0" }]);
			expect(
				screen.getByRole("button", { name: "Restart to update to 2.0.0" }),
			).toBeEnabled();
		});

		describe("when an update is available", () => {
			let app: UpdatingApp;
			beforeEach(() => {
				app = UpdatingApp.withTwoRepositories();
				app.reports(updateIn("available"));
			});

			it("downloads the version the title bar names", async () => {
				app.host.seedResponse("updates_download", updateIn("ready"));
				await app.launch();

				await press("Download update 2.0.0");

				expect(app.host.sent("updates_download")).toEqual([
					{ version: "2.0.0" },
				]);
			});

			it("opens the panel on why a download failed", async () => {
				const message = "The update signature or signed version is invalid";
				app.host.seedResponse(
					"updates_download",
					updateIn("available", { message }),
				);
				await app.launch();

				await press("Download update 2.0.0");

				const panel = within(app.panel());
				expect(panel.getByRole("status")).toHaveTextContent(message);
				expect(
					panel.getByRole("button", { name: "Download 2.0.0" }),
				).toBeEnabled();
			});

			it("keeps the update in the title bar while the sidebar is collapsed", async () => {
				await app.launch();

				await fireEvent.keyDown(window, { key: "j", ctrlKey: true });
				await repliesShown();

				expect(
					within(screen.getByRole("banner")).getByRole("button", {
						name: "Download update 2.0.0",
					}),
				).toBeVisible();
			});

			it("keeps one update button when another repository shows", async () => {
				await app.launch();
				screen.getByRole("button", { name: "Download update 2.0.0" }).focus();

				await app.activate("other");
				await repliesShown();

				expect(
					screen.getAllByRole("button", { name: "Download update 2.0.0" }),
				).toHaveLength(1);
			});

			it("keeps the open panel when the sidebar switches to reviews", async () => {
				await app.launch();
				await fireEvent.mouseEnter(
					screen.getByRole("button", { name: "Download update 2.0.0" }),
				);

				await app.enterReview();

				expect(app.panel()).toBeVisible();
			});

			it("closes the panel and not the diff under it on Escape", async () => {
				const readme = makeFile("README.md");
				app.host.seedResponse("get_status", {
					unstaged: [readme],
					staged: [],
					conflicted: [],
				});
				app.host.seedResponse("diff_unstaged", changedFile([], readme.path));
				await app.launch();
				await fireEvent.click(await screen.findByText(readme.path));
				await vi.dynamicImportSettled();
				await repliesShown();
				const trigger = screen.getByRole("button", {
					name: "Download update 2.0.0",
				});
				trigger.focus();
				await repliesShown();

				await fireEvent.keyDown(trigger, { key: "Escape" });

				expect(app.openPanel()).toBeNull();
				expect(
					screen.getByRole("button", { name: "Close diff" }),
				).toBeVisible();
			});
		});

		describe("from the native menu", () => {
			it.each(["idle", "available", "ready"] as const)(
				"checks for an update in %s state",
				async (phase) => {
					const app = UpdatingApp.withOneRepository();
					app.reports(updateIn(phase));
					app.host.seedResponse("updates_check", updateIn(phase));
					await app.launch();

					await app.checkFromMenu();

					expect(app.host.count("updates_check")).toBe(1);
				},
			);

			it.each(["downloading", "recovery"] as const)(
				"shows the update without checking in %s state",
				async (phase) => {
					const app = UpdatingApp.withOneRepository();
					app.reports(updateIn(phase));
					await app.launch();

					await app.checkFromMenu();

					expect(app.panel()).toBeVisible();
					expect(app.host.count("updates_check")).toBe(0);
				},
			);
		});
	});
});
