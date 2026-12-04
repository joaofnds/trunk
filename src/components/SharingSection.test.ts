import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { aSharingState } from "../__tests__/helpers/sharing-fixture.js";
import { type SharingState, UNMAP_COMMAND } from "../lib/sharing.js";
import SharingSection from "./SharingSection.svelte";

const ON = { kind: "on", canTurnOn: false, canTurnOff: true } as const;
const PARTLY = { kind: "partly-on", canTurnOff: true } as const;

/** The section over `current`, which keeps every step and copy it asks for,
 *  and can be shown over another state as the dialog would. */
function shown(
	current: SharingState | null,
	{ problems = [] as string[], busy = false, turningOn = false } = {},
) {
	const asked: string[] = [];
	const section = render(SharingSection, {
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

	return {
		asked,
		over: (props: { current?: SharingState; busy?: boolean }) =>
			section.rerender(props),
	};
}

function question(): HTMLElement | null {
	return screen.queryByText("Turn off sharing?");
}

function theSwitch(): HTMLElement {
	return screen.getByRole("switch", { name: "Share this Mac's repositories" });
}

describe("SharingSection", () => {
	it("names this Mac as its other machines reach it", () => {
		shown(aSharingState());

		const thisMac = screen.getByRole("group", { name: "This Mac" });
		expect(thisMac).toHaveTextContent(/delta\s*delta\.tail1234\.ts\.net/);
	});

	it("turns sharing on from the switch", async () => {
		const { asked } = shown(aSharingState());

		await fireEvent.click(theSwitch());

		expect(asked).toEqual(["turn on"]);
	});

	it("shows no status while sharing is off", () => {
		shown(aSharingState());

		expect(screen.queryByText("Status")).toBeNull();
	});

	it("says where other machines open a Mac that shares", () => {
		shown(aSharingState(ON));

		expect(screen.getByRole("status")).toHaveTextContent(
			"open this Mac's repositories at delta.tail1234.ts.net",
		);
	});

	it("asks before turning sharing off, and says how long a push has", async () => {
		const { asked } = shown(aSharingState({ ...ON, cutAfterSeconds: 45 }));

		await fireEvent.click(theSwitch());

		expect(screen.getByText(/after 45 seconds is cut/)).toBeVisible();
		expect(asked).toEqual([]);
	});

	it("turns sharing off once the user confirms", async () => {
		const { asked } = shown(aSharingState(ON));
		await fireEvent.click(theSwitch());

		await fireEvent.click(screen.getByRole("button", { name: "Turn Off" }));

		expect(asked).toEqual(["turn off"]);
	});

	it("keeps sharing on when the user changes their mind", async () => {
		const { asked } = shown(aSharingState(ON));
		await fireEvent.click(theSwitch());

		await fireEvent.click(screen.getByRole("button", { name: "Keep Sharing" }));

		expect(question()).toBeNull();
		expect(asked).toEqual([]);
	});

	it("keeps the fine print behind About sharing", () => {
		shown(aSharingState());

		expect(
			screen.getByText(/public certificate log/).closest("details"),
		).not.toHaveAttribute("open");
	});

	describe("while any piece of sharing is in place", () => {
		it.each([
			"on",
			"on-not-answering",
			"partly-on",
			"turned-off-in-login-items",
			"unavailable",
			"blocked-by-mapping",
			"blocked-by-squatter",
		] as const)(
			"shows the switch on in %s, and asks before turning it off",
			async (kind) => {
				shown(aSharingState({ kind, canTurnOn: false, canTurnOff: true }));

				await fireEvent.click(theSwitch());

				expect(theSwitch()).toBeChecked();
				expect(question()).toBeVisible();
			},
		);
	});

	describe("when the Turn Off question is open", () => {
		it("closes it when another step starts", async () => {
			shown(aSharingState(PARTLY));
			await fireEvent.click(theSwitch());

			await fireEvent.click(
				screen.getByRole("button", { name: "Finish Turning On" }),
			);

			expect(question()).toBeNull();
		});

		it("hides it while a step runs", async () => {
			const section = shown(aSharingState(ON));
			await fireEvent.click(theSwitch());

			await section.over({ busy: true });

			expect(question()).toBeNull();
		});

		it("does not ask it again once sharing stood otherwise", async () => {
			const section = shown(aSharingState(ON));
			await fireEvent.click(theSwitch());

			await section.over({ current: aSharingState() });
			await section.over({ current: aSharingState(ON) });

			expect(question()).toBeNull();
		});
	});

	describe("when a Turn On is under way", () => {
		it("holds the switch on, and says so", () => {
			shown(aSharingState(), { busy: true, turningOn: true });

			expect(theSwitch()).toBeChecked();
			expect(theSwitch()).toHaveAttribute("aria-busy", "true");
		});

		it("says what the step does", () => {
			shown(aSharingState(), { busy: true, turningOn: true });

			expect(screen.getByRole("status")).toHaveTextContent(
				"Starting the listener",
			);
		});
	});

	describe("while a step runs", () => {
		it.each([
			["Restart Sharing", { kind: "on-not-answering", canTurnOff: true }],
			["Finish Turning On", PARTLY],
			["Turn Off", PARTLY],
			[
				"Open Login Items",
				{ kind: "turned-off-in-login-items", canTurnOff: true },
			],
		] as const)("holds %s", (name, state) => {
			shown(aSharingState(state), { busy: true });

			expect(screen.getByRole("button", { name })).toBeDisabled();
		});
	});

	describe("when this Mac cannot share", () => {
		const unavailable = {
			kind: "unavailable",
			reasons: [
				"more than one account can sign in to this Mac: ada, eve",
				"MagicDNS is off for this tailnet",
			],
			canTurnOn: false,
		} as const;

		it("holds the switch off", () => {
			shown(aSharingState(unavailable));

			expect(theSwitch()).not.toBeChecked();
			expect(theSwitch()).toBeDisabled();
		});

		it("lists why, a sentence each", () => {
			shown(aSharingState(unavailable));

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

		it("shows a reason and a problem given twice, once each time", () => {
			shown(
				aSharingState({
					kind: "unavailable",
					reasons: ["Tailscale is not installed", "Tailscale is not installed"],
					canTurnOn: false,
				}),
				{ problems: ["the plist: busy", "the plist: busy"] },
			);

			const reasons = screen.getByRole("list", {
				name: "Why this Mac cannot share",
			});
			expect(within(reasons).getAllByRole("listitem")).toHaveLength(2);
			expect(screen.getAllByRole("alert")).toHaveLength(2);
		});
	});

	describe("when another Serve mapping holds the sharing port", () => {
		const blocked = {
			kind: "blocked-by-mapping",
			mapping: "http://127.0.0.1:3773",
			canTurnOn: false,
		} as const;

		it("names the mapping", () => {
			shown(aSharingState(blocked));

			expect(screen.getByRole("status")).toHaveTextContent(
				"mapped by Tailscale Serve to http://127.0.0.1:3773",
			);
		});

		it("copies the command that removes it", async () => {
			const { asked } = shown(aSharingState(blocked));

			await fireEvent.click(
				screen.getByRole("button", { name: "Copy command" }),
			);

			expect(asked).toEqual([`copy ${UNMAP_COMMAND}`]);
		});
	});

	describe("when another program holds the listener's port", () => {
		it("names the program", () => {
			shown(
				aSharingState({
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
		it("opens Login Items", async () => {
			const { asked } = shown(
				aSharingState({
					kind: "turned-off-in-login-items",
					canTurnOn: false,
					canTurnOff: true,
				}),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Open Login Items" }),
			);

			expect(asked).toEqual(["open login items"]);
		});
	});

	describe("when sharing is on and nothing answers", () => {
		it("says why the listener stopped", () => {
			shown(
				aSharingState({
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
			const { asked } = shown(
				aSharingState({
					kind: "on-not-answering",
					stopped: "x",
					canTurnOff: true,
				}),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Restart Sharing" }),
			);

			expect(asked).toEqual(["turn on"]);
		});
	});

	describe("when sharing is partly on", () => {
		it("finishes turning it on", async () => {
			const { asked } = shown(aSharingState(PARTLY));

			await fireEvent.click(
				screen.getByRole("button", { name: "Finish Turning On" }),
			);

			expect(asked).toEqual(["turn on"]);
		});

		it("clears what is left without asking", async () => {
			const { asked } = shown(aSharingState(PARTLY));

			await fireEvent.click(screen.getByRole("button", { name: "Turn Off" }));

			expect(asked).toEqual(["turn off"]);
		});
	});

	describe("when Tailscale does not say this Mac's name", () => {
		it("names it by its host name, and says Tailscale is not connected", () => {
			shown(
				aSharingState({ machine: { name: "ada-studio", tailnetName: null } }),
			);

			expect(screen.getByRole("group", { name: "This Mac" })).toHaveTextContent(
				/ada-studio\s*Not connected to Tailscale/,
			);
		});
	});

	describe("off macOS", () => {
		it("says only that sharing is available there", () => {
			shown(
				aSharingState({
					kind: "other-system",
					canTurnOn: false,
					canTurnOff: false,
					machine: null,
				}),
			);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Sharing is available on macOS",
			);
			expect(screen.queryByText(/Mac/)).toBeNull();
			expect(screen.queryByRole("switch")).toBeNull();
			expect(screen.queryByRole("button")).toBeNull();
		});
	});

	describe("when the last step could not do everything", () => {
		it("says what was left", () => {
			shown(aSharingState(PARTLY), {
				problems: ["the Serve mapping: Tailscale is not running"],
			});

			expect(screen.getByRole("alert")).toHaveTextContent(
				"the Serve mapping: Tailscale is not running",
			);
		});
	});

	describe("before the state arrives", () => {
		it("says it is reading, and offers nothing", () => {
			shown(null);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Reading how sharing stands",
			);
			expect(screen.queryByRole("button")).toBeNull();
			expect(screen.queryByRole("switch")).toBeNull();
		});
	});
});
