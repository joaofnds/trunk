import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import type { SharingState } from "../lib/sharing.js";
import SharingSection from "./SharingSection.svelte";

function standing(overrides: Partial<SharingState>): SharingState {
	return {
		kind: "off",
		reasons: [],
		accounts: [],
		mapping: null,
		squatter: null,
		stopped: null,
		canTurnOn: true,
		canTurnOff: false,
		machine: { name: "delta", tailnetName: "delta.tail1234.ts.net" },
		cutAfterSeconds: 30,
		...overrides,
	};
}

function shown(
	state: SharingState | null,
	problems: string[] = [],
	busy = false,
) {
	const handlers = {
		onturnon: vi.fn(),
		onturnoff: vi.fn(),
		onopenloginitems: vi.fn(),
	};
	render(SharingSection, {
		props: { state, busy, problems, ...handlers },
	});
	return handlers;
}

describe("SharingSection", () => {
	it("holds Turn On on a Mac more than one person signs in to and names the accounts", () => {
		shown(
			standing({
				kind: "unavailable",
				reasons: ["more than one account can sign in to this Mac"],
				accounts: ["ada", "eve"],
				canTurnOn: false,
			}),
		);

		expect(screen.getByRole("button", { name: "Turn On" })).toBeDisabled();
		const reasons = screen.getByRole("list", {
			name: "Why this Mac cannot share",
		});
		expect(within(reasons).getByText(/more than one account/)).toBeVisible();
		expect(screen.getByText("ada, eve")).toBeVisible();
		expect(screen.queryByRole("button", { name: "Turn Off" })).toBeNull();
	});

	it("offers Turn On when sharing is off", async () => {
		const handlers = shown(standing({}));

		await fireEvent.click(screen.getByRole("button", { name: "Turn On" }));

		expect(handlers.onturnon).toHaveBeenCalledOnce();
		expect(screen.getByRole("status")).toHaveTextContent("Sharing is off");
	});

	it("discloses the certificate log beside Turn On", () => {
		shown(standing({}));

		expect(screen.getByText(/public certificate log/)).toBeVisible();
	});

	it("warns beside Turn On that a repository in a folder macOS guards waits for an answer", () => {
		shown(standing({}));

		expect(screen.getByText(/Documents, Desktop/)).toBeVisible();
	});

	it("offers only Turn Off once sharing is on, and says what it cuts", async () => {
		const handlers = shown(
			standing({ kind: "on", canTurnOn: false, canTurnOff: true }),
		);

		await fireEvent.click(screen.getByRole("button", { name: "Turn Off" }));

		expect(handlers.onturnoff).toHaveBeenCalledOnce();
		expect(screen.queryByRole("button", { name: "Turn On" })).toBeNull();
		expect(screen.getByText(/disconnects open viewers/)).toBeVisible();
	});

	it("names another mapping of the sharing port and the command that removes it", () => {
		shown(
			standing({
				kind: "blocked-by-mapping",
				mapping: "http://127.0.0.1:3773",
				canTurnOn: false,
			}),
		);

		expect(screen.getByText(/http:\/\/127\.0\.0\.1:3773/)).toBeVisible();
		expect(
			screen.getByText("tailscale serve --https=47801 --set-path=/ off"),
		).toBeVisible();
	});

	it("opens Login Items for a listener turned off there", async () => {
		const handlers = shown(
			standing({
				kind: "turned-off-in-login-items",
				canTurnOn: false,
				canTurnOff: true,
			}),
		);

		await fireEvent.click(
			screen.getByRole("button", { name: "Open Login Items" }),
		);

		expect(handlers.onopenloginitems).toHaveBeenCalledOnce();
	});

	it("says why a listener that is on stopped", () => {
		shown(
			standing({
				kind: "on-not-answering",
				stopped: "this Mac does not share",
				canTurnOff: true,
			}),
		);

		expect(
			screen.getByText("The listener stopped: this Mac does not share"),
		).toBeVisible();
	});

	it("shows what a step could not do", () => {
		shown(standing({ kind: "partly-on", canTurnOff: true }), [
			"the Serve mapping: Tailscale is not running",
		]);

		expect(screen.getByRole("alert")).toHaveTextContent(
			"the Serve mapping: Tailscale is not running",
		);
	});

	it("holds Turn On and Turn Off while a step runs", () => {
		shown(
			standing({ kind: "partly-on", canTurnOn: true, canTurnOff: true }),
			[],
			true,
		);

		expect(screen.getByRole("button", { name: "Turn On" })).toBeDisabled();
		expect(screen.getByRole("button", { name: "Turn Off" })).toBeDisabled();
	});

	it("holds Open Login Items while a step runs", () => {
		shown(
			standing({ kind: "turned-off-in-login-items", canTurnOff: true }),
			[],
			true,
		);

		expect(
			screen.getByRole("button", { name: "Open Login Items" }),
		).toBeDisabled();
	});

	it("names the program holding the listener's port and holds Turn On", () => {
		shown(
			standing({
				kind: "blocked-by-squatter",
				squatter: "/usr/bin/nc",
				canTurnOn: false,
			}),
		);

		expect(
			screen.getByText("/usr/bin/nc listens on port 47811. Quit it to share."),
		).toBeVisible();
		expect(screen.getByRole("button", { name: "Turn On" })).toBeDisabled();
	});

	it("shows a reason and a problem given twice, once each time", () => {
		shown(
			standing({
				kind: "unavailable",
				reasons: ["Tailscale is not installed", "Tailscale is not installed"],
				canTurnOn: false,
			}),
			["the plist: busy", "the plist: busy"],
		);

		const reasons = screen.getByRole("list", {
			name: "Why this Mac cannot share",
		});
		expect(within(reasons).getAllByRole("listitem")).toHaveLength(2);
		expect(
			within(screen.getByRole("alert")).getAllByRole("listitem"),
		).toHaveLength(2);
	});

	it("says off macOS only that sharing is available there", () => {
		shown(
			standing({ kind: "other-system", canTurnOn: false, canTurnOff: false }),
		);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Sharing is available on macOS",
		);
		expect(screen.queryByText(/Mac/)).toBeNull();
		expect(screen.queryByRole("button")).toBeNull();
	});

	it("says it is reading before the state arrives", () => {
		shown(null);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Reading how sharing stands",
		);
		expect(screen.queryByRole("button")).toBeNull();
	});
});
