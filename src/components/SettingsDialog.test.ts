import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { mockedBackend } from "../__tests__/helpers/backend-call.js";
import { aSharingState } from "../__tests__/helpers/sharing-fixture.js";
import type { SharingState, SharingTurnedOff } from "../lib/command-replies.js";
import { safeInvoke } from "../lib/invoke.js";
import { UNMAP_COMMAND } from "../lib/sharing.js";
import SettingsDialog from "./SettingsDialog.svelte";

vi.mock("../lib/invoke.js", async () => {
	const actual =
		await vi.importActual<typeof import("../lib/invoke.js")>(
			"../lib/invoke.js",
		);
	return { ...actual, safeInvoke: vi.fn() };
});

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

/** How sharing stands in `kind`, with Turn On offered only while it is off. */
function sharingAs(kind: SharingState["kind"]): SharingState {
	return aSharingState({
		kind,
		canTurnOn: kind === "off",
		canTurnOff: kind !== "off",
	});
}

/** A backend whose sharing commands answer as `answers` says, each read of how
 *  sharing stands with what `answers.state` holds at the time. */
function backend(answers: {
	state: () => SharingState;
	turnOn?: () => SharingState;
	turnOff?: () => SharingTurnedOff | Promise<SharingTurnedOff>;
	openLoginItems?: () => void;
}) {
	mockedBackend(safeInvoke).mockImplementation(async (command) => {
		if (command === "sharing_state") return answers.state();
		if (command === "sharing_turn_on" && answers.turnOn)
			return answers.turnOn();
		if (command === "sharing_turn_off" && answers.turnOff)
			return answers.turnOff();
		if (command === "sharing_open_login_items" && answers.openLoginItems)
			return answers.openLoginItems();
		throw new Error(`${command} is not answered here`);
	});
}

/** The switch that turns sharing on and off, once the first read is shown. */
function sharingSwitch(): Promise<HTMLElement> {
	return screen.findByRole("switch", { name: "Share this Mac's repositories" });
}

function failing(message: string): () => never {
	return () => {
		throw new Error(message);
	};
}

describe("SettingsDialog", () => {
	it("reads sharing again when the window gets the focus back", async () => {
		let now = sharingAs("turned-off-in-login-items");
		backend({ state: () => now });
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		expect(
			await screen.findByText("Trunk isn't allowed to run in the background."),
		).toBeVisible();
		now = sharingAs("on");

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(
			await screen.findByText("Your other Macs see this Mac as delta."),
		).toBeVisible();
	});

	it("says the read failed when reading again on the window's return fails", async () => {
		let read: () => SharingState = () => sharingAs("on");
		backend({ state: () => read() });
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		expect(
			await screen.findByText("Your other Macs see this Mac as delta."),
		).toBeVisible();
		read = failing("Tailscale did not answer in time");

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(
			await screen.findByText("Couldn't read how sharing stands."),
		).toBeVisible();
	});

	it("says why sharing could not be read when its first read fails", async () => {
		backend({ state: failing("HOME is not set") });

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(
			await screen.findByText("Couldn't read how sharing stands."),
		).toBeVisible();
		expect(screen.getByText("HOME is not set")).toBeInTheDocument();
	});

	it("reads sharing once when its first read fails", async () => {
		let reads = 0;
		backend({
			state: () => {
				reads += 1;
				throw new Error("HOME is not set");
			},
		});

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(
			await screen.findByText("Couldn't read how sharing stands."),
		).toBeVisible();
		expect(reads).toBe(1);
	});

	it("shows how sharing stands once a read succeeds after a failed one", async () => {
		let read: () => SharingState = failing("HOME is not set");
		backend({ state: () => read() });
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		expect(
			await screen.findByText("Couldn't read how sharing stands."),
		).toBeVisible();
		read = () => sharingAs("on");

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(
			await screen.findByText("Your other Macs see this Mac as delta."),
		).toBeVisible();
	});

	it("shows how sharing stands once a read succeeds after a failed step", async () => {
		backend({
			state: () => sharingAs("on"),
			turnOff: failing("the plist could not be removed: Input/output error"),
		});
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		await fireEvent.click(await sharingSwitch());
		expect(
			await screen.findByText("Sharing couldn't turn off completely."),
		).toBeVisible();

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(
			await screen.findByText("Your other Macs see this Mac as delta."),
		).toBeVisible();
	});

	it("says sharing is turning off while Turn Off runs", async () => {
		backend({
			state: () => sharingAs("on"),
			turnOff: () => new Promise<SharingTurnedOff>(() => undefined),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(await sharingSwitch());

		expect(await screen.findByText("Turning off…")).toBeVisible();
	});

	it("says Turn On failed, and why", async () => {
		backend({
			state: () => sharingAs("off"),
			turnOn: failing(
				"The listener is not answering: it did not start in time",
			),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(await sharingSwitch());

		expect(await screen.findByText("Sharing couldn't turn on.")).toBeVisible();
		expect(
			screen.getByText(
				"The listener is not answering: it did not start in time",
			),
		).toBeInTheDocument();
	});

	it("says Turn Off left pieces in place, and which", async () => {
		backend({
			state: () => sharingAs("on"),
			turnOff: () => ({
				state: sharingAs("partly-on"),
				left: ["the Serve mapping: serve config denied"],
			}),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(await sharingSwitch());

		expect(
			await screen.findByText("Sharing couldn't turn off completely."),
		).toBeVisible();
		expect(
			screen.getByText("the Serve mapping: serve config denied"),
		).toBeInTheDocument();
	});

	it("says System Settings did not open, and why", async () => {
		backend({
			state: () => sharingAs("turned-off-in-login-items"),
			openLoginItems: failing("System Settings is not installed"),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(
			await screen.findByRole("button", { name: "Open Login Items…" }),
		);

		expect(
			await screen.findByText("System Settings didn't open."),
		).toBeVisible();
		expect(
			screen.getByText("System Settings is not installed"),
		).toBeInTheDocument();
	});

	it("lists Sharing as the section on show", async () => {
		backend({ state: () => sharingAs("off") });

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(
			await screen.findByRole("option", { name: "Sharing" }),
		).toHaveAttribute("aria-selected", "true");
		expect(screen.getByRole("heading", { name: "Sharing" })).toBeVisible();
	});

	it("closes from the button in its title bar", async () => {
		backend({ state: () => sharingAs("off") });
		const closes: string[] = [];
		render(SettingsDialog, {
			props: { focused: true, onclose: () => closes.push("closed") },
		});

		await fireEvent.click(screen.getByRole("button", { name: "Close" }));

		expect(closes).toEqual(["closed"]);
	});

	it("titles the window above the section on show", async () => {
		backend({ state: () => sharingAs("off") });

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(
			await screen.findByRole("heading", { name: "Settings", level: 2 }),
		).toBeVisible();
		expect(
			screen.getByRole("heading", { name: "Sharing", level: 3 }),
		).toBeVisible();
	});

	it("copies the command that frees the sharing port", async () => {
		backend({
			state: () =>
				aSharingState({
					kind: "blocked-by-mapping",
					mapping: "http://127.0.0.1:3000",
					canTurnOn: false,
				}),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(
			await screen.findByRole("button", { name: "Copy Command" }),
		);

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(UNMAP_COMMAND);
	});

	it("says nothing of this Mac's repositories off macOS", async () => {
		backend({
			state: () =>
				aSharingState({
					kind: "other-system",
					canTurnOn: false,
					machine: null,
				}),
		});

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(
			await screen.findByText("Sharing is available on macOS."),
		).toBeVisible();
		expect(screen.queryByText(/this Mac's repositories/)).toBeNull();
	});
});
