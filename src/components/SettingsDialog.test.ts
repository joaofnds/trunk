import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { safeInvoke } from "../lib/invoke.js";
import type { SharingState, TurnedOff } from "../lib/sharing.js";
import SettingsDialog from "./SettingsDialog.svelte";

vi.mock("../lib/invoke.js", async () => {
	const actual =
		await vi.importActual<typeof import("../lib/invoke.js")>(
			"../lib/invoke.js",
		);
	return { ...actual, safeInvoke: vi.fn() };
});

function standing(kind: SharingState["kind"]): SharingState {
	return {
		kind,
		reasons: [],
		accounts: [],
		mapping: null,
		squatter: null,
		stopped: null,
		canTurnOn: kind === "off",
		canTurnOff: kind !== "off",
		machine: { name: "delta", tailnetName: "delta.tail1234.ts.net" },
		cutAfterSeconds: 30,
	};
}

/** A backend whose sharing commands answer as `answers` says, each read of how
 *  sharing stands with what `answers.state` holds at the time. */
function backend(answers: {
	state: () => SharingState;
	turnOn?: () => SharingState;
	turnOff?: () => TurnedOff;
}) {
	vi.mocked(safeInvoke).mockImplementation(async (command) => {
		if (command === "sharing_state") return answers.state();
		if (command === "sharing_turn_on" && answers.turnOn)
			return answers.turnOn();
		if (command === "sharing_turn_off" && answers.turnOff)
			return answers.turnOff();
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
		let now = standing("turned-off-in-login-items");
		backend({ state: () => now });
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		expect(await screen.findByText("Off in Login Items")).toBeVisible();
		now = standing("on");

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(await screen.findByText("On")).toBeVisible();
	});

	it("says why sharing could not be read again when the window gets the focus back", async () => {
		let read: () => SharingState = () => standing("on");
		backend({ state: () => read() });
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		expect(await screen.findByText("On")).toBeVisible();
		read = failing("Tailscale did not answer in time");

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(await screen.findByRole("alert")).toHaveTextContent(
			"Tailscale did not answer in time",
		);
	});

	it("says why sharing could not be read when its first read fails", async () => {
		backend({ state: failing("HOME is not set") });

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(await screen.findByRole("alert")).toHaveTextContent(
			"HOME is not set",
		);
		expect(screen.queryByText("Reading how sharing stands…")).toBeNull();
	});

	it("shows why Turn On failed", async () => {
		backend({
			state: () => standing("off"),
			turnOn: failing(
				"The listener is not answering: it did not start in time",
			),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(await sharingSwitch());

		expect(await screen.findByRole("alert")).toHaveTextContent(
			"The listener is not answering: it did not start in time",
		);
	});

	it("shows each piece Turn Off could not remove", async () => {
		backend({
			state: () => standing("on"),
			turnOff: () => ({
				state: standing("partly-on"),
				left: ["the Serve mapping: serve config denied"],
			}),
		});
		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		await fireEvent.click(await sharingSwitch());
		await fireEvent.click(screen.getByRole("button", { name: "Turn Off" }));

		expect(await screen.findByRole("alert")).toHaveTextContent(
			"the Serve mapping: serve config denied",
		);
	});

	it("lists Sharing as the section on show", async () => {
		backend({ state: () => standing("off") });

		render(SettingsDialog, { props: { focused: true, onclose: vi.fn() } });

		expect(
			await screen.findByRole("option", { name: "Sharing" }),
		).toHaveAttribute("aria-selected", "true");
		expect(screen.getByRole("heading", { name: "Sharing" })).toBeVisible();
	});

	it("closes from the button in its title bar", async () => {
		backend({ state: () => standing("off") });
		const closes: string[] = [];
		render(SettingsDialog, {
			props: { focused: true, onclose: () => closes.push("closed") },
		});

		await fireEvent.click(screen.getByRole("button", { name: "Close" }));

		expect(closes).toEqual(["closed"]);
	});
});
