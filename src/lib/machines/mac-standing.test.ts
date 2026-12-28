import { describe, expect, it } from "vitest";
import { unreached } from "../../__tests__/helpers/machines/unreached-mac.js";
import type { FolderThere, Mac, Recent } from "../command-replies.js";
import { TrunkError } from "../trunk-error.js";
import {
	failedWith,
	folderFailure,
	macsNotice,
	standingOf,
} from "./mac-standing.js";

const NOW_MINUTE = Math.floor(Date.parse("2026-12-09T12:00:00Z") / 60_000);

const m5p: Mac = { name: "m5p", online: true, last_seen: null };
const uscca: Mac = {
	name: "uscca",
	online: false,
	last_seen: "2026-11-24T02:14:57.1Z",
};

const sharing: Recent = { kind: "sharing", repositories: [], dropped: 0 };

describe("how a Mac stands", () => {
	it("is offline, with when the tailnet last saw it, and is not asked", () => {
		expect(standingOf(uscca, undefined, NOW_MINUTE)).toEqual({
			label: "Offline · seen 15d ago",
			tone: "off",
			sharing: false,
		});
	});

	it("is being asked while an online Mac has not answered", () => {
		expect(standingOf(m5p, undefined, NOW_MINUTE)).toMatchObject({
			label: "Asking…",
			tone: "busy",
			sharing: false,
		});
	});

	it("is sharing once it lists its repositories", () => {
		expect(standingOf(m5p, sharing, NOW_MINUTE)).toMatchObject({
			label: "Sharing",
			tone: "on",
			sharing: true,
		});
	});

	it.each([
		["not_sharing", "Not sharing", "Turn on Sharing in Trunk's Settings there"],
		[
			"no_answer",
			"Did not answer",
			"It may be asleep, or a firewall drops the connection",
		],
		["full", "Full", "It serves as many windows as it can. Close one of them"],
		[
			"busy",
			"Can't take it now",
			"Trunk there may be updating or stopping. If it lasts, Trunk's Settings there says why",
		],
		[
			"not_serving",
			"Not serving",
			"Sharing is set up there, but its listener is not running. Trunk's Settings there says why",
		],
		[
			"broken_sharing",
			"Sharing is broken",
			"Turn Sharing off and on again in Trunk's Settings there",
		],
	])("names why it could not be reached: %s", (reason, label, advice) => {
		expect(standingOf(m5p, unreached(reason), NOW_MINUTE)).toMatchObject({
			label,
			advice,
			sharing: false,
		});
	});

	it("says in its own words which end to update when it runs another version", () => {
		const why =
			"it runs Trunk 0.79.1, older than this Mac's 0.79.2, so open Trunk there to update it";

		expect(
			standingOf(m5p, unreached("other_version", why), NOW_MINUTE),
		).toMatchObject({
			label: "Another version",
			advice:
				"It runs Trunk 0.79.1, older than this Mac's 0.79.2, so open Trunk there to update it",
		});
	});

	it("says why in its words for any other reason", () => {
		expect(
			standingOf(
				m5p,
				unreached("other", "it could not be reached"),
				NOW_MINUTE,
			),
		).toMatchObject({
			label: "Can't reach",
			advice: "It could not be reached",
		});
	});

	it("offers to reconnect a Mac the window lost", () => {
		expect(
			standingOf(m5p, { kind: "not_connected" }, NOW_MINUTE),
		).toMatchObject({
			label: "Not connected",
			advice: "Choose it to reconnect",
			reconnects: true,
		});
	});

	it.each([
		[1, "1 repository not shown"],
		[2, "2 repositories not shown"],
	])(
		"says so where it leaves out %i of its repositories",
		(dropped, advice) => {
			expect(
				standingOf(m5p, { ...sharing, dropped }, NOW_MINUTE),
			).toMatchObject({ advice });
		},
	);
});

describe("what the picker says of the Macs as a whole", () => {
	it("says nothing where there is no Tailscale or nothing is wrong", () => {
		expect(macsNotice({ kind: "no_tailscale" })).toBeNull();
		expect(macsNotice({ kind: "listed", macs: [m5p], https: true })).toBeNull();
	});

	it("says why it lists no Mac", () => {
		expect(
			macsNotice({
				kind: "off",
				why: "Tailscale is not connected on this machine",
			}),
		).toBe("Tailscale is not connected on this machine");
		expect(macsNotice({ kind: "tagged" })).toBe(
			"This Mac is tagged in Tailscale, so no Mac is its own",
		);
		expect(macsNotice({ kind: "no_magic_dns" })).toBe(
			"MagicDNS is off for the tailnet, so no Mac can be reached by name. Turn it on in Tailscale's admin console",
		);
	});

	it("warns that no Mac can share without HTTPS certificates", () => {
		expect(macsNotice({ kind: "listed", macs: [m5p], https: false })).toBe(
			"HTTPS certificates may be off for the tailnet, and no Mac can share without them",
		);
	});
});

describe("why a Mac could not answer", () => {
	it.each<[string, FolderThere]>([
		["/opt/x does not exist", { kind: "failed", why: "/opt/x does not exist" }],
		[
			"Did not answer. It may be asleep, or a firewall drops the connection",
			{ kind: "unreached", reason: "no_answer", why: "timed out" },
		],
		[
			"Can't reach. The connection reset",
			{ kind: "unreached", reason: "other", why: "the connection reset" },
		],
		[
			"Not connected. Go back and choose the Mac to reconnect",
			{ kind: "not_connected" },
		],
		["Can't reach. Tailscale is not installed here", { kind: "unavailable" }],
	])("says %j where it could not list a folder", (text, folder) => {
		expect(folderFailure(folder)).toBe(text);
	});

	it("says what failed in the words of the error a question to a Mac failed with", () => {
		expect([
			failedWith(
				new TrunkError({ code: "machine_unreachable", message: "No route" }),
			),
			failedWith("it broke"),
		]).toEqual([
			{ kind: "failed", why: "No route" },
			{ kind: "failed", why: "it broke" },
		]);
	});

	it("says nothing went wrong with a listed folder", () => {
		expect(
			folderFailure({
				kind: "listed",
				name: "tailnet://m5p/Users/ada/code",
				path: "/Users/ada/code",
				repository: false,
				entries: [],
				dropped: 0,
			}),
		).toBeNull();
	});

	it("says nothing went wrong while a folder is still being listed", () => {
		expect(folderFailure(undefined)).toBeNull();
	});
});
