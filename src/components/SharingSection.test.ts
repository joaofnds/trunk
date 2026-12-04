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
		...overrides,
	};
}

function shown(state: SharingState | null, problems: string[] = []) {
	const handlers = {
		onturnon: vi.fn(),
		onturnoff: vi.fn(),
		onopenloginitems: vi.fn(),
	};
	render(SharingSection, {
		props: { state, busy: false, problems, ...handlers },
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

	it("offers Turn On beside the certificate log disclosure when sharing is off", async () => {
		const handlers = shown(standing({}));

		await fireEvent.click(screen.getByRole("button", { name: "Turn On" }));

		expect(handlers.onturnon).toHaveBeenCalledOnce();
		expect(screen.getByText(/public certificate log/)).toBeVisible();
		expect(screen.getByText(/Documents, Desktop/)).toBeVisible();
		expect(screen.getByRole("status")).toHaveTextContent("Sharing is off");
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
		expect(screen.getByText("tailscale serve --https=47801 off")).toBeVisible();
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

	it("says it is reading before the state arrives", () => {
		shown(null);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Reading how sharing stands",
		);
		expect(screen.queryByRole("button")).toBeNull();
	});
});
