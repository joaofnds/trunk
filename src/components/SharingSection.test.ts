import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { type SharingState, UNMAP_COMMAND } from "../lib/sharing.js";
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

const ON = { kind: "on", canTurnOn: false, canTurnOff: true } as const;

/** The section over `current`, which keeps every step and copy it asks for. */
function shown(
	current: SharingState | null,
	{ problems = [] as string[], busy = false, turningOn = false } = {},
) {
	const asked: string[] = [];
	render(SharingSection, {
		props: {
			current,
			turningOn,
			busy,
			problems,
			onturnon: () => asked.push("turn on"),
			onturnoff: () => asked.push("turn off"),
			onopenloginitems: () => asked.push("open login items"),
			oncopy: (command) => asked.push(`copy ${command}`),
		},
	});

	return asked;
}

function theSwitch(): HTMLElement {
	return screen.getByRole("switch", { name: "Share this Mac's repositories" });
}

describe("SharingSection", () => {
	it("names this Mac as its other machines reach it", () => {
		shown(standing({}));

		const thisMac = screen.getByRole("group", { name: "This Mac" });
		expect(thisMac).toHaveTextContent(/delta\s*delta\.tail1234\.ts\.net/);
	});

	it("turns sharing on from the switch", async () => {
		const asked = shown(standing({}));

		await fireEvent.click(theSwitch());

		expect(asked).toEqual(["turn on"]);
	});

	it("shows no status while sharing is off", () => {
		shown(standing({}));

		expect(screen.queryByText("Status")).toBeNull();
	});

	it("says where other machines open a Mac that shares", () => {
		shown(standing(ON));

		expect(screen.getByRole("status")).toHaveTextContent(
			"open this Mac's repositories at delta.tail1234.ts.net",
		);
	});

	it("asks before turning sharing off, and says how long a push has", async () => {
		const asked = shown(standing({ ...ON, cutAfterSeconds: 45 }));

		await fireEvent.click(theSwitch());

		expect(screen.getByText(/after 45 seconds is cut/)).toBeVisible();
		expect(asked).toEqual([]);
	});

	it("turns sharing off once the user confirms", async () => {
		const asked = shown(standing(ON));
		await fireEvent.click(theSwitch());

		await fireEvent.click(screen.getByRole("button", { name: "Turn Off" }));

		expect(asked).toEqual(["turn off"]);
	});

	it("keeps sharing on when the user changes their mind", async () => {
		const asked = shown(standing(ON));
		await fireEvent.click(theSwitch());

		await fireEvent.click(screen.getByRole("button", { name: "Keep Sharing" }));

		expect(screen.queryByText(/Turn off sharing\?/)).toBeNull();
		expect(asked).toEqual([]);
	});

	it("keeps the fine print behind About sharing", () => {
		shown(standing({}));

		expect(
			screen.getByText(/public certificate log/).closest("details"),
		).not.toHaveAttribute("open");
	});

	it("says what was left when the last step could not do everything", () => {
		shown(standing({ kind: "partly-on", canTurnOff: true }), {
			problems: ["the Serve mapping: Tailscale is not running"],
		});

		expect(screen.getByRole("alert")).toHaveTextContent(
			"the Serve mapping: Tailscale is not running",
		);
	});

	it("says it is reading before the state arrives", () => {
		shown(null);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Reading how sharing stands",
		);
	});

	describe("when a Turn On is under way", () => {
		it("holds the switch on, and says so", () => {
			shown(standing({}), { busy: true, turningOn: true });

			expect(theSwitch()).toBeChecked();
			expect(theSwitch()).toHaveAttribute("aria-busy", "true");
		});

		it("says what the step does", () => {
			shown(standing({}), { busy: true, turningOn: true });

			expect(screen.getByRole("status")).toHaveTextContent(
				"Starting the listener",
			);
		});
	});

	describe("when this Mac cannot share", () => {
		const unavailable = {
			kind: "unavailable",
			reasons: [
				"more than one account can sign in to this Mac",
				"MagicDNS is off for this tailnet",
			],
			accounts: ["ada", "eve"],
			canTurnOn: false,
		} as const;

		it("holds the switch off", () => {
			shown(standing(unavailable));

			expect(theSwitch()).toBeDisabled();
		});

		it("lists why, naming every account that can sign in", () => {
			shown(standing(unavailable));

			const reasons = screen.getByRole("list", {
				name: "Why this Mac cannot share",
			});
			expect(
				within(reasons)
					.getAllByRole("listitem")
					.map((r) => r.textContent),
			).toEqual([
				"More than one account can sign in to this Mac: ada, eve.",
				"MagicDNS is off for this tailnet.",
			]);
		});
	});

	describe("when another Serve mapping holds the sharing port", () => {
		const blocked = {
			kind: "blocked-by-mapping",
			mapping: "http://127.0.0.1:3773",
			canTurnOn: false,
		} as const;

		it("names the mapping", () => {
			shown(standing(blocked));

			expect(screen.getByRole("status")).toHaveTextContent(
				"mapped by Tailscale Serve to http://127.0.0.1:3773",
			);
		});

		it("copies the command that removes it", async () => {
			const asked = shown(standing(blocked));

			await fireEvent.click(
				screen.getByRole("button", { name: "Copy command" }),
			);

			expect(asked).toEqual([`copy ${UNMAP_COMMAND}`]);
		});
	});

	describe("when another program holds the listener's port", () => {
		it("names the program", () => {
			shown(
				standing({
					kind: "blocked-by-squatter",
					squatter: "/usr/bin/nc",
					canTurnOn: false,
				}),
			);

			expect(screen.getByRole("status")).toHaveTextContent(
				"/usr/bin/nc holds the port sharing listens on. Quit it to share.",
			);
		});
	});

	describe("when the listener is turned off in Login Items", () => {
		const loginItems = {
			kind: "turned-off-in-login-items",
			canTurnOn: false,
			canTurnOff: true,
		} as const;

		it("opens Login Items", async () => {
			const asked = shown(standing(loginItems));

			await fireEvent.click(
				screen.getByRole("button", { name: "Open Login Items" }),
			);

			expect(asked).toEqual(["open login items"]);
		});

		it("holds Open Login Items while a step runs", () => {
			shown(standing(loginItems), { busy: true });

			expect(
				screen.getByRole("button", { name: "Open Login Items" }),
			).toBeDisabled();
		});
	});

	describe("when sharing is on and nothing answers", () => {
		it("says why the listener stopped", () => {
			shown(
				standing({
					kind: "on-not-answering",
					stopped: "the sharing secret could not be read",
					canTurnOff: true,
				}),
			);

			expect(screen.getByRole("status")).toHaveTextContent(
				"nothing answers: the sharing secret could not be read.",
			);
		});

		it("restarts the listener", async () => {
			const asked = shown(
				standing({ kind: "on-not-answering", stopped: "x", canTurnOff: true }),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Restart Sharing" }),
			);

			expect(asked).toEqual(["turn on"]);
		});
	});

	describe("when sharing is partly on", () => {
		const partly = { kind: "partly-on", canTurnOff: true } as const;

		it("finishes turning it on", async () => {
			const asked = shown(standing(partly));

			await fireEvent.click(
				screen.getByRole("button", { name: "Finish Turning On" }),
			);

			expect(asked).toEqual(["turn on"]);
		});

		it("clears what is left without asking", async () => {
			const asked = shown(standing(partly));

			await fireEvent.click(screen.getByRole("button", { name: "Turn Off" }));

			expect(asked).toEqual(["turn off"]);
		});
	});

	describe("when Tailscale does not say this Mac's name", () => {
		it("names it by its computer name, off a tailnet", () => {
			shown(standing({ machine: { name: "ada-studio", tailnetName: null } }));

			expect(screen.getByRole("group", { name: "This Mac" })).toHaveTextContent(
				/ada-studio\s*Not on a tailnet/,
			);
		});
	});

	describe("off macOS", () => {
		const elsewhere = {
			kind: "other-system",
			canTurnOn: false,
			canTurnOff: false,
			machine: null,
		} as const;

		it("says sharing is available on macOS", () => {
			shown(standing(elsewhere));

			expect(screen.getByRole("status")).toHaveTextContent(
				"Sharing is available on macOS",
			);
		});

		it("names no machine and holds the switch", () => {
			shown(standing(elsewhere));

			expect(screen.queryByRole("group", { name: "This Mac" })).toBeNull();
			expect(theSwitch()).toBeDisabled();
		});
	});
});
