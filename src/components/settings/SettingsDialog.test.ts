import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aSharingState } from "../../__tests__/helpers/sharing-fixture.js";
import {
	failing,
	ShownSettings,
	sharingAs,
} from "../../__tests__/helpers/shown-settings.js";
import { UNMAP_COMMAND } from "../../lib/machines/sharing.js";
import SettingsDialog from "./SettingsDialog.svelte";

const SHARING = "Your other Macs see this Mac as delta.";
const UNREAD = "Couldn't read how sharing stands.";

describe(SettingsDialog, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("titles the window above the section on show", async () => {
		host.seedResponse("sharing_state", sharingAs("off"));

		await ShownSettings.show();

		expect(
			screen.getByRole("heading", { name: "Settings", level: 2 }),
		).toBeVisible();
		expect(
			screen.getByRole("heading", { name: "Sharing", level: 3 }),
		).toBeVisible();
	});

	it("lists Sharing as the section on show", async () => {
		host.seedResponse("sharing_state", sharingAs("off"));

		await ShownSettings.show();

		expect(screen.getByRole("option", { name: "Sharing" })).toHaveAttribute(
			"aria-selected",
			"true",
		);
	});

	it("closes from the button in its title bar", async () => {
		host.seedResponse("sharing_state", sharingAs("off"));
		const settings = await ShownSettings.show();

		await press("Close");

		expect(settings.closes).toBe(1);
	});

	it("copies the command that frees the sharing port", async () => {
		host.seedResponse(
			"sharing_state",
			aSharingState({
				kind: "blocked-by-mapping",
				mapping: "http://127.0.0.1:3000",
				canTurnOn: false,
			}),
		);
		await ShownSettings.show();

		await press("Copy Command");

		expect(host.clipboard.text).toBe(UNMAP_COMMAND);
	});

	it("says nothing of this Mac's repositories off macOS", async () => {
		host.seedResponse(
			"sharing_state",
			aSharingState({ kind: "other-system", canTurnOn: false, machine: null }),
		);

		await ShownSettings.show();

		expect(screen.getByText("Sharing is available on macOS.")).toBeVisible();
		expect(screen.queryByText(/this Mac's repositories/)).toBeNull();
	});

	describe("when the first read of sharing fails", () => {
		beforeEach(() => {
			host.answers("sharing_state", failing("HOME is not set"));
		});

		it("says so, and why", async () => {
			await ShownSettings.show();

			expect(screen.getByText(UNREAD)).toBeVisible();
			expect(screen.getByText("HOME is not set")).toBeInTheDocument();
		});

		it("does not read again by itself", async () => {
			await ShownSettings.show();

			expect(host.count("sharing_state")).toBe(1);
		});

		it("shows how sharing stands once the user returns to the window and a read succeeds", async () => {
			const settings = await ShownSettings.show();
			host.answers("sharing_state", () => sharingAs("on"));

			await settings.leaveAndReturn();

			expect(screen.getByText(SHARING)).toBeVisible();
		});
	});

	describe("when the user returns to the window", () => {
		it("reads sharing again", async () => {
			host.answers("sharing_state", () =>
				sharingAs("turned-off-in-login-items"),
			);
			const settings = await ShownSettings.show();
			host.answers("sharing_state", () => sharingAs("on"));

			await settings.leaveAndReturn();

			expect(screen.getByText(SHARING)).toBeVisible();
		});

		it("says so when that read fails", async () => {
			host.answers("sharing_state", () => sharingAs("on"));
			const settings = await ShownSettings.show();
			host.answers(
				"sharing_state",
				failing("Tailscale did not answer in time"),
			);

			await settings.leaveAndReturn();

			expect(screen.getByText(UNREAD)).toBeVisible();
		});
	});

	describe("turning sharing on", () => {
		it("says it failed, and why", async () => {
			const why = "The listener is not answering: it did not start in time";
			host.seedResponse("sharing_state", sharingAs("off"));
			host.answers("sharing_turn_on", failing(why));
			const settings = await ShownSettings.show();

			await settings.turnSwitch();

			expect(screen.getByText("Sharing couldn't turn on.")).toBeVisible();
			expect(screen.getByText(why)).toBeInTheDocument();
		});

		it("says System Settings did not open, and why", async () => {
			host.seedResponse(
				"sharing_state",
				sharingAs("turned-off-in-login-items"),
			);
			host.answers(
				"sharing_open_login_items",
				failing("System Settings is not installed"),
			);
			await ShownSettings.show();

			await press("Open Login Items…");

			expect(screen.getByText("System Settings didn't open.")).toBeVisible();
			expect(
				screen.getByText("System Settings is not installed"),
			).toBeInTheDocument();
		});
	});

	describe("turning sharing off", () => {
		beforeEach(() => {
			host.seedResponse("sharing_state", sharingAs("on"));
		});

		it("says it is under way", async () => {
			host.holdNextReply("sharing_turn_off");
			const settings = await ShownSettings.show();

			await settings.turnSwitch();

			expect(screen.getByText("Turning off…")).toBeVisible();
		});

		it("says it left pieces in place, and which", async () => {
			const left = "the Serve mapping: serve config denied";
			host.seedResponse("sharing_turn_off", {
				state: sharingAs("partly-on"),
				left: [left],
			});
			const settings = await ShownSettings.show();

			await settings.turnSwitch();

			expect(
				screen.getByText("Sharing couldn't turn off completely."),
			).toBeVisible();
			expect(screen.getByText(left)).toBeInTheDocument();
		});

		it("shows how sharing stands once the user returns after a failure", async () => {
			host.answers(
				"sharing_turn_off",
				failing("the plist could not be removed: Input/output error"),
			);
			const settings = await ShownSettings.show();
			await settings.turnSwitch();

			await settings.leaveAndReturn();

			expect(screen.getByText(SHARING)).toBeVisible();
			expect(
				screen.queryByText("Sharing couldn't turn off completely."),
			).toBeNull();
		});
	});
});
