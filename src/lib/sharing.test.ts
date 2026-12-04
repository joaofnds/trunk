import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
	LISTENER_PORT,
	SHARING_PORT,
	type SharingState,
	standing,
	turnOffWarning,
	UNMAP_COMMAND,
} from "./sharing.js";

/** The number a Rust source under `src-tauri/src` gives the item `pattern` matches. */
function backend(path: string, pattern: RegExp): number {
	const source = readFileSync(
		resolve(process.cwd(), "src-tauri/src", path),
		"utf8",
	);
	const found = source.match(pattern);
	if (found?.[1] === undefined) throw new Error(`${pattern} not in ${path}`);
	return Number(found[1]);
}

describe("sharing's ports", () => {
	it("serve the sharing port the backend maps", () => {
		expect(SHARING_PORT).toBe(
			backend("serve/mod.rs", /pub const SERVE_PORT: u16 = (\d+);/),
		);
	});

	it("reach the listener on the port the backend's listener answers on", () => {
		expect(LISTENER_PORT).toBe(
			backend(
				"sharing/agent.rs",
				/macro_rules! listener_port \{\s*\(\) => \{\s*(\d+)/,
			),
		);
	});
});

describe("UNMAP_COMMAND", () => {
	it("removes only the sharing port's root handler, the one in Trunk's way", () => {
		expect(UNMAP_COMMAND).toBe(
			"tailscale serve --https=47801 --set-path=/ off",
		);
	});
});

/** How sharing stands on a Mac that can share and has it off, with `changes`. */
function aState(changes: Partial<SharingState> = {}): SharingState {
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
		...changes,
	};
}

describe("standing", () => {
	it.each([
		["off", "off", "Off"],
		["on", "on", "On"],
		["on-not-answering", "attention", "Not answering"],
		["partly-on", "attention", "Partly on"],
		["turned-off-in-login-items", "attention", "Off in Login Items"],
		["blocked-by-mapping", "off", "Port in use"],
		["blocked-by-squatter", "off", "Port in use"],
		["unavailable", "off", "Unavailable"],
		["other-system", "off", "macOS only"],
	] as const)("reads %s as %s, in the word %s", (kind, tone, short) => {
		const read = standing(aState({ kind }), false);

		expect([read.tone, read.short]).toEqual([tone, short]);
	});

	it("says where other machines open a sharing Mac", () => {
		expect(standing(aState({ kind: "on" }), false).sentence).toBe(
			"Your other machines open this Mac's repositories at delta.tail1234.ts.net.",
		);
	});

	it("says what a step under way does, whatever the state was", () => {
		expect(standing(aState(), true)).toEqual(
			expect.objectContaining({
				short: "Turning on",
				sentence: "Starting the listener and asking Tailscale to publish it.",
			}),
		);
	});

	it("names every account that can sign in among the reasons a Mac cannot share", () => {
		const read = standing(
			aState({
				kind: "unavailable",
				reasons: [
					"more than one account can sign in to this Mac",
					"MagicDNS is off for this tailnet",
				],
				accounts: ["ada", "eve"],
			}),
			false,
		);

		expect(read.blockers).toEqual([
			"More than one account can sign in to this Mac: ada, eve.",
			"MagicDNS is off for this tailnet.",
		]);
	});

	it("counts the reasons a Mac cannot share when there are several", () => {
		const read = standing(
			aState({ kind: "unavailable", reasons: ["one", "two"] }),
			false,
		);

		expect(read.sentence).toBe("This Mac cannot share yet, for 2 reasons.");
	});

	it("gives the command that frees the sharing port from another mapping", () => {
		const read = standing(
			aState({ kind: "blocked-by-mapping", mapping: "http://127.0.0.1:3000" }),
			false,
		);

		expect([read.sentence, read.command]).toEqual([
			"Port 47801 is already mapped by Tailscale Serve to http://127.0.0.1:3000. Remove that mapping to share.",
			UNMAP_COMMAND,
		]);
	});

	it("names the program that holds the listener's port", () => {
		const read = standing(
			aState({ kind: "blocked-by-squatter", squatter: "/usr/local/bin/web" }),
			false,
		);

		expect(read.sentence).toBe(
			"/usr/local/bin/web holds the port sharing listens on. Quit it to share.",
		);
	});

	it("sends the user to Login Items when the listener is turned off there", () => {
		expect(
			standing(aState({ kind: "turned-off-in-login-items" }), false).loginItems,
		).toBe(true);
	});
});

describe("turnOffWarning", () => {
	it("says how long a push still running has once sharing turns off", () => {
		expect(turnOffWarning(aState({ cutAfterSeconds: 45 }))).toBe(
			"Machines viewing this Mac's repositories disconnect, and a push still running after 45 seconds is cut.",
		);
	});
});
