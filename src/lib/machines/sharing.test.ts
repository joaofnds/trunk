import { describe, expect, it } from "vitest";
import {
	aSharingState as aState,
	SHARING_KINDS,
} from "../../__tests__/helpers/sharing-fixture.js";
import { aboutSharing, failedStanding, standing } from "./sharing.js";

describe(standing, () => {
	it.each([
		["off", "off"],
		["on", "on"],
		["on-not-answering", "attention"],
		["partly-on", "attention"],
		["turned-off-in-login-items", "attention"],
		["blocked-by-mapping", "attention"],
		["blocked-by-squatter", "attention"],
		["unavailable", "attention"],
		["other-system", "off"],
	] as const)("reads %s in the %s tone", (kind, tone) => {
		expect(standing(aState(SHARING_KINDS[kind]), null).tone).toBe(tone);
	});

	it("names a sharing Mac as its other Macs see it", () => {
		expect(standing(aState({ kind: "on" }), null).sentence).toBe(
			"Your other Macs see this Mac as delta.",
		);
	});

	it.each(["off", "on-not-answering", "partly-on"] as const)(
		"says a Turn On from %s is under way, and offers nothing",
		(kind) => {
			expect(standing(aState(SHARING_KINDS[kind]), "turn-on")).toEqual({
				tone: "busy",
				sentence: "Turning on…",
				reasons: [],
				fix: null,
				details: [],
			});
		},
	);

	it.each(["on", "on-not-answering", "partly-on"] as const)(
		"says a Turn Off from %s is under way, and offers nothing",
		(kind) => {
			expect(standing(aState(SHARING_KINDS[kind]), "turn-off")).toEqual({
				tone: "busy",
				sentence: "Turning off…",
				reasons: [],
				fix: null,
				details: [],
			});
		},
	);

	it.each([
		["on-not-answering", "Restart", "turn-on"],
		["partly-on", "Finish Setup", "turn-on"],
		["turned-off-in-login-items", "Open Login Items…", "open-login-items"],
	] as const)("offers to fix %s with %s", (kind, label, runs) => {
		expect(standing(aState(SHARING_KINDS[kind]), null).fix).toEqual({
			label,
			runs,
		});
	});

	it("offers to copy the command that frees the sharing port", () => {
		const read = standing(
			aState({ ...SHARING_KINDS["blocked-by-mapping"], port: 50_123 }),
			null,
		);

		expect(read.fix).toEqual({
			label: "Copy Command",
			runs: "copy-command",
			command: "tailscale serve --https=50123 --set-path=/ off",
		});
	});

	it.each(["on", "off", "unavailable", "blocked-by-squatter"] as const)(
		"offers no fix for %s",
		(kind) => {
			expect(standing(aState(SHARING_KINDS[kind]), null).fix).toBeNull();
		},
	);

	it("says this Mac can't share, with each reason as a sentence", () => {
		const read = standing(
			aState({
				kind: "unavailable",
				reasons: [
					"more than one account can sign in to this Mac: ada, eve",
					"MagicDNS is off for this tailnet",
				],
			}),
			null,
		);

		expect(read).toEqual({
			tone: "attention",
			sentence: "This Mac can't share.",
			reasons: [
				"More than one account can sign in to this Mac: ada, eve.",
				"MagicDNS is off for this tailnet.",
			],
			fix: null,
			details: [],
		});
	});

	it("says the user's words for a stopped listener, and keeps its cause for Details", () => {
		const read = standing(
			aState({
				kind: "on-not-answering",
				stopped: "the sharing secret could not be read",
			}),
			null,
		);

		expect(read).toEqual({
			tone: "attention",
			sentence:
				"Trunk's background service stopped. Restarting it usually fixes this.",
			reasons: [],
			fix: { label: "Restart", runs: "turn-on" },
			details: ["The sharing secret could not be read."],
		});
	});

	it("keeps the mapping in the sharing port's way for Details", () => {
		const read = standing(
			aState({
				kind: "blocked-by-mapping",
				port: 47801,
				mapping: "http://127.0.0.1:3000",
			}),
			null,
		);

		expect(read).toEqual({
			tone: "attention",
			sentence: "Another Tailscale Serve setup uses the port sharing needs.",
			reasons: [],
			fix: {
				label: "Copy Command",
				runs: "copy-command",
				command: "tailscale serve --https=47801 --set-path=/ off",
			},
			details: ["Tailscale Serve maps port 47801 to http://127.0.0.1:3000."],
		});
	});

	it("names the program that holds the listener's port, and keeps where it runs from for Details", () => {
		const read = standing(
			aState({ kind: "blocked-by-squatter", squatter: "/usr/local/bin/web" }),
			null,
		);

		expect(read).toEqual({
			tone: "attention",
			sentence: "Another program is using the port sharing needs: web.",
			reasons: [],
			fix: null,
			details: ["It runs from /usr/local/bin/web."],
		});
	});

	it("names a program given by its name alone, with nothing more for Details", () => {
		const read = standing(
			aState({ kind: "blocked-by-squatter", squatter: "node" }),
			null,
		);

		expect([read.sentence, read.details]).toEqual([
			"Another program is using the port sharing needs: node.",
			[],
		]);
	});

	it("says a sharing Mac with no name can be opened from the others", () => {
		expect(
			standing(aState({ kind: "on" }, { machine: null }), null).sentence,
		).toBe("Your other Macs can open this Mac's repositories.");
	});
});

describe(failedStanding, () => {
	it.each([
		["read", "Could not read how sharing stands."],
		["turn-on", "Could not turn on sharing."],
		["turn-off", "Could not turn sharing off completely."],
		["open-login-items", "Could not open System Settings."],
	] as const)(
		"says the %s step failed, and offers to try it again",
		(step, sentence) => {
			const read = failedStanding({ step, causes: ["the plist: busy"] });

			expect(read).toEqual({
				tone: "attention",
				sentence,
				reasons: [],
				fix: { label: "Retry", runs: step },
				details: ["the plist: busy"],
			});
		},
	);
});

describe(aboutSharing, () => {
	it("says how long a push still running has once sharing turns off", () => {
		expect(
			aboutSharing(aState({ kind: "off" }, { cutAfterSeconds: 45 })),
		).toContain(
			"Turning sharing off disconnects the Macs viewing this one, and cuts a push still running after 45 seconds.",
		);
	});
});
