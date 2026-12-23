import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { NO_UPDATES } from "./__tests__/helpers/no-updates.js";
import { press } from "./__tests__/helpers/press-button.js";
import { UpdatingApp } from "./__tests__/helpers/updating-app.js";
import type { UpdateStatus } from "./lib/command-replies.js";
import type { TrunkError } from "./lib/invoke.js";

const RELEASE_PAGE = "https://github.com/joaofnds/trunk/releases/tag/v2.0.0";
const UNREACHABLE: TrunkError = {
	code: "update_undelivered",
	message: "GitHub is unavailable",
};
const available: UpdateStatus = {
	...NO_UPDATES,
	phase: "available",
	version: "2.0.0",
};

let app: UpdatingApp;
beforeEach(() => {
	app = UpdatingApp.withoutRepository();
	app.host.seedResponse("updates_check", available);
});

async function start(): Promise<void> {
	app.start();
	await app.settle();
}

describe("App GitHub release checks", () => {
	describe("from the native menu", () => {
		it("offers the release it found", async () => {
			await start();

			await app.checkFromMenu();

			const panel = within(app.panel());
			expect(panel.getByText("Version 2.0.0 is available.")).toBeVisible();
			expect(
				panel.getByRole("button", { name: "Download update" }),
			).toBeEnabled();
			expect(
				panel.getByRole("link", { name: "Update details" }),
			).toHaveAttribute("href", RELEASE_PAGE);
		});

		it("says why a check failed and offers another", async () => {
			await start();
			app.host.refusesNext("updates_check", UNREACHABLE);

			await app.checkFromMenu();

			const panel = within(app.panel());
			expect(panel.getByRole("alert")).toHaveTextContent(UNREACHABLE.message);
			expect(
				panel.getByRole("button", { name: "Check for updates" }),
			).toBeEnabled();
		});
	});

	describe("by itself", () => {
		it("offers the release in the title bar and opens no panel", async () => {
			await start();

			await app.untilFirstCheck();

			expect(
				screen.getByRole("button", { name: "Download update 2.0.0" }),
			).toBeEnabled();
			expect(app.openPanel()).toBeNull();
		});

		it("says nothing of a check that failed", async () => {
			await start();
			app.host.refusesNext("updates_check", UNREACHABLE);

			await app.untilFirstCheck();

			expect(app.host.count("updates_check")).toBe(1);
			expect(app.openPanel()).toBeNull();
			expect(screen.queryByRole("alert")).toBeNull();
		});
	});

	describe("in a copy that does not install its own updates", () => {
		it.each([false, true])(
			"opens the release page from the title bar when eligible is %s",
			async (eligible) => {
				app.reports({ ...available, eligible });
				await start();

				await press("Download update 2.0.0");

				expect(app.host.opener.opened).toEqual([RELEASE_PAGE]);
				expect(app.host.count("updates_download")).toBe(0);
			},
		);

		it("opens the release page from the panel", async () => {
			app.reports(available);
			await start();
			await fireEvent.mouseEnter(
				screen.getByRole("button", { name: "Download update 2.0.0" }),
			);

			await press("Download update");

			expect(app.host.opener.opened).toEqual([RELEASE_PAGE]);
			expect(app.host.count("updates_download")).toBe(0);
		});
	});
});
