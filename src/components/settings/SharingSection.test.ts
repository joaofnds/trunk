import { fireEvent, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	sharingDetails,
	sharingSwitch,
	showSharing,
	switchGreyed,
} from "../../__tests__/helpers/settings/shown-sharing.js";
import {
	aSharingState,
	SHARING_KINDS,
} from "../../__tests__/helpers/sharing-fixture.js";
import type { Trouble } from "../../lib/machines/sharing.js";
import SharingSection from "./SharingSection.svelte";

const ON = aSharingState(
	{ kind: "on" },
	{ canTurnOn: false, canTurnOff: true },
);
const WHAT_IT_DOES =
	"For Macs signed in to Tailscale as you. Trunk doesn't need to be open here.";
const UNMAP_COMMAND = "tailscale serve --https=47801 --set-path=/ off";
const PARTLY = aSharingState({ kind: "partly-on" }, { canTurnOff: true });

describe(SharingSection, () => {
	it("turns sharing on from the switch", async () => {
		const { asked } = showSharing(aSharingState());

		await fireEvent.click(sharingSwitch());

		expect(asked).toEqual(["turn-on"]);
	});

	it("turns sharing off from the switch without asking", async () => {
		const { asked } = showSharing(ON);

		await fireEvent.click(sharingSwitch());

		expect(asked).toEqual(["turn-off"]);
	});

	it("says what sharing does while it is off", () => {
		showSharing(aSharingState());

		expect(screen.getByText(WHAT_IT_DOES)).toBeVisible();
	});

	it("says nothing in its status while sharing is off", () => {
		showSharing(aSharingState());

		expect(screen.getByRole("status")).toBeEmptyDOMElement();
	});

	it("says what happens next in the status region it already had", async () => {
		const section = showSharing(aSharingState());
		const region = screen.getByRole("status");

		await section.over({ underway: "turn-on" });

		expect(screen.getByRole("status")).toBe(region);
		expect(region).toHaveTextContent("Turning on…");
	});

	it("names this Mac as the other Macs see it while it shares", () => {
		showSharing(ON);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Your other Macs see this Mac as delta.",
		);
	});

	it("says what sharing does only while it is off", () => {
		showSharing(ON);

		expect(screen.queryByText(WHAT_IT_DOES)).toBeNull();
	});

	it("keeps behind About sharing how long a push has once sharing turns off", () => {
		showSharing({ ...ON, cutAfterSeconds: 45 });

		expect(
			screen.getByText(/after 45 seconds/).closest("details"),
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
		] as const)("shows the switch on in %s", (kind) => {
			showSharing(
				aSharingState(SHARING_KINDS[kind], {
					canTurnOn: false,
					canTurnOff: true,
				}),
			);

			expect(sharingSwitch()).toBeChecked();
		});
	});

	describe("when a Turn On is under way", () => {
		it("shows the switch on, and holds it", () => {
			showSharing(aSharingState(), { underway: "turn-on" });

			expect(sharingSwitch()).toBeChecked();
			expect(sharingSwitch()).toHaveAttribute("aria-busy", "true");
		});

		it("says it is turning on", () => {
			showSharing(aSharingState(), { underway: "turn-on" });

			expect(screen.getByRole("status")).toHaveTextContent("Turning on…");
		});
	});

	describe("when a Turn Off is under way", () => {
		it("shows the switch off, and holds it", () => {
			showSharing(ON, { underway: "turn-off" });

			expect(sharingSwitch()).not.toBeChecked();
			expect(sharingSwitch()).toHaveAttribute("aria-busy", "true");
		});

		it("draws the switch off rather than grey, since sharing could turn off when it began", () => {
			showSharing(ON, { underway: "turn-off" });

			expect(switchGreyed()).toBe(false);
		});

		it("says it is turning off", () => {
			showSharing(ON, { underway: "turn-off" });

			expect(screen.getByRole("status")).toHaveTextContent("Turning off…");
		});
	});

	describe("while a step runs", () => {
		it.each([
			[
				"Restart",
				aSharingState(SHARING_KINDS["on-not-answering"], { canTurnOff: true }),
			],
			["Finish Setup", PARTLY],
			[
				"Open Login Items…",
				aSharingState(
					{ kind: "turned-off-in-login-items" },
					{ canTurnOff: true },
				),
			],
		] as const)("holds %s", (name, state) => {
			showSharing(state, { underway: "read" });

			expect(screen.getByRole("button", { name })).toBeDisabled();
		});

		it("shows the fix whose step runs as busy under its own label", () => {
			showSharing(
				aSharingState(
					{ kind: "turned-off-in-login-items" },
					{ canTurnOff: true },
				),
				{ underway: "open-login-items" },
			);

			const fix = screen.getByRole("button", { name: "Open Login Items…" });
			expect(fix).toHaveAttribute("aria-busy", "true");
			expect(fix).toBeEnabled();
		});

		it("keeps the switch grey through a read while this Mac cannot share", () => {
			showSharing(
				aSharingState(SHARING_KINDS.unavailable, {
					canTurnOn: false,
					canTurnOff: false,
				}),
				{ underway: "read" },
			);

			expect(switchGreyed()).toBe(true);
		});

		it("leaves Copy Command to be pressed, since copying takes no step", () => {
			showSharing(
				aSharingState(SHARING_KINDS["blocked-by-mapping"], {
					canTurnOn: false,
				}),
				{
					underway: "read",
				},
			);

			expect(
				screen.getByRole("button", { name: "Copy Command" }),
			).toBeEnabled();
		});
	});

	describe("when this Mac cannot share", () => {
		const unavailable = aSharingState(
			{
				kind: "unavailable",
				reasons: [
					"more than one account can sign in to this Mac: ada, eve",
					"MagicDNS is off for this tailnet",
				],
			},
			{ canTurnOn: false },
		);

		it("says so", () => {
			showSharing(unavailable);

			expect(screen.getByRole("status")).toHaveTextContent(
				"This Mac can't share.",
			);
		});

		it("holds the switch off", () => {
			showSharing(unavailable);

			expect(sharingSwitch()).not.toBeChecked();
			expect(sharingSwitch()).toBeDisabled();
		});

		it("lists why, a sentence each", () => {
			showSharing(unavailable);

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
		const blocked = aSharingState(
			{
				kind: "blocked-by-mapping",
				port: 47801,
				mapping: "http://127.0.0.1:3773",
			},
			{ canTurnOn: false },
		);

		it("copies the command that removes it", async () => {
			const { asked } = showSharing(blocked);

			await fireEvent.click(
				screen.getByRole("button", { name: "Copy Command" }),
			);

			expect(asked).toEqual([`copy ${UNMAP_COMMAND}`]);
		});

		it("keeps the mapping and the command behind Details", () => {
			showSharing(blocked);

			expect(sharingDetails()).not.toHaveAttribute("open");
			expect(sharingDetails()).toHaveTextContent(
				`Tailscale Serve maps port 47801 to http://127.0.0.1:3773. ${UNMAP_COMMAND}`,
			);
		});

		it("offers one control that copies the command", () => {
			showSharing(blocked);

			expect(screen.getAllByRole("button", { name: /copy/i })).toHaveLength(1);
		});

		it("sets the command in the small mono step, under the sentence's weight", () => {
			showSharing(blocked);

			expect(screen.getByText(UNMAP_COMMAND)).toHaveClass(
				"font-mono",
				"text-small",
			);
		});
	});

	describe("when another program holds the listener's port", () => {
		const held = aSharingState(
			{
				kind: "blocked-by-squatter",
				squatter: "/usr/bin/nc",
			},
			{ canTurnOn: false },
		);

		it("names the program", () => {
			showSharing(held);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Another program is using the port sharing needs: nc.",
			);
		});

		it("keeps where the program runs from behind Details", () => {
			showSharing(held);

			expect(sharingDetails()).toHaveTextContent("It runs from /usr/bin/nc.");
		});
	});

	describe("when the listener is turned off in Login Items", () => {
		it("opens Login Items", async () => {
			const { asked } = showSharing(
				aSharingState(
					{
						kind: "turned-off-in-login-items",
					},
					{ canTurnOn: false, canTurnOff: true },
				),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Open Login Items…" }),
			);

			expect(asked).toEqual(["open-login-items"]);
		});
	});

	describe("when sharing is on and nothing answers", () => {
		const stopped = aSharingState(
			{
				kind: "on-not-answering",
				stopped: "the sharing secret could not be read",
			},
			{ canTurnOff: true },
		);

		it("restarts the listener", async () => {
			const { asked } = showSharing(stopped);

			await fireEvent.click(screen.getByRole("button", { name: "Restart" }));

			expect(asked).toEqual(["turn-on"]);
		});

		it("keeps why the listener stopped behind Details", () => {
			showSharing(stopped);

			expect(sharingDetails()).not.toHaveAttribute("open");
			expect(sharingDetails()).toHaveTextContent(
				"The sharing secret could not be read.",
			);
		});
	});

	describe("when sharing is partly on", () => {
		it("finishes setting it up", async () => {
			const { asked } = showSharing(PARTLY);

			await fireEvent.click(
				screen.getByRole("button", { name: "Finish Setup" }),
			);

			expect(asked).toEqual(["turn-on"]);
		});
	});

	describe("when a step failed", () => {
		const trouble: Trouble = {
			step: "turn-off",
			causes: ["the Serve mapping: Tailscale is not running"],
		};

		it("says which, in place of how sharing stands", () => {
			showSharing(PARTLY, { trouble });

			expect(screen.getByRole("status")).toHaveTextContent(
				"Sharing couldn't turn off completely.",
			);
		});

		it("keeps what failed behind Details", () => {
			showSharing(PARTLY, { trouble });

			expect(sharingDetails()).toHaveTextContent(
				"the Serve mapping: Tailscale is not running",
			);
		});

		it("says nothing of what sharing does beside it while sharing is off", () => {
			showSharing(aSharingState(), {
				trouble: { step: "turn-on", causes: ["Tailscale is not running"] },
			});

			expect(screen.queryByText(WHAT_IT_DOES)).toBeNull();
		});

		it("tries the step again", async () => {
			const { asked } = showSharing(PARTLY, { trouble });

			await fireEvent.click(screen.getByRole("button", { name: "Try Again" }));

			expect(asked).toEqual(["turn-off"]);
		});
	});

	describe("off macOS", () => {
		it("says only that sharing is available there", () => {
			showSharing(
				aSharingState(
					{ kind: "other-system" },
					{ canTurnOn: false, canTurnOff: false, machine: null },
				),
			);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Sharing is available on macOS",
			);
			expect(screen.queryByText(/Mac/)).toBeNull();
			expect(screen.queryByRole("switch")).toBeNull();
			expect(screen.queryByRole("button")).toBeNull();
		});
	});

	describe("before the state arrives", () => {
		it("says it is reading, and offers nothing", () => {
			showSharing(null);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Reading how sharing stands",
			);
			expect(screen.queryByRole("button")).toBeNull();
			expect(screen.queryByRole("switch")).toBeNull();
		});

		describe("when the first read failed", () => {
			const trouble: Trouble = { step: "read", causes: ["HOME is not set"] };

			it("says so", () => {
				showSharing(null, { trouble });

				expect(screen.getByRole("status")).toHaveTextContent(
					"Couldn't read how sharing stands.",
				);
			});

			it("reads it again", async () => {
				const { asked } = showSharing(null, { trouble });

				await fireEvent.click(
					screen.getByRole("button", { name: "Try Again" }),
				);

				expect(asked).toEqual(["read"]);
			});
		});
	});
});
