import { render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import { safeInvoke } from "../lib/invoke.js";
import type { SharingState } from "../lib/sharing.js";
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
	};
}

/** Answer `sharing_state` with each of `states` in turn. */
function reads(...states: SharingState[]) {
	const answers = [...states];
	vi.mocked(safeInvoke).mockImplementation(async (command) => {
		if (command !== "sharing_state") throw new Error(`unexpected ${command}`);
		const answer = answers.shift();
		if (answer === undefined) throw new Error("read once too often");
		return answer;
	});
}

describe("SettingsDialog", () => {
	it("reads sharing again when the window gets the focus back", async () => {
		reads(standing("turned-off-in-login-items"), standing("on"));
		const dialog = render(SettingsDialog, {
			props: { focused: true, onclose: vi.fn() },
		});
		expect(
			await screen.findByText("Sharing is turned off in Login Items"),
		).toBeVisible();

		await dialog.rerender({ focused: false });
		await dialog.rerender({ focused: true });

		expect(await screen.findByText("Sharing is on")).toBeVisible();
		expect(vi.mocked(safeInvoke)).toHaveBeenCalledTimes(2);
	});
});
