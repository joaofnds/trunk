import { describe, expect, it } from "vitest";
import {
	type EntryThere,
	type FolderThere,
	failedWith,
	folderFailure,
	folderItems,
	type Mac,
	macsNotice,
	pickerItems,
	type Recent,
	shownPath,
	standingOf,
	viewLabels,
	wayBack,
} from "./machines-picker.js";

const NOW_MINUTE = Math.floor(Date.parse("2026-12-09T12:00:00Z") / 60_000);

const m5p: Mac = { name: "m5p", online: true, last_seen: null };
const uscca: Mac = {
	name: "uscca",
	online: false,
	last_seen: "2026-11-24T02:14:57.1Z",
};

const sharing: Recent = {
	kind: "sharing",
	repositories: [
		{ name: "tailnet://m5p/Users/ada/atlas", path: "/Users/ada/atlas" },
		{ name: "tailnet://m5p/Users/ada/trunk", path: "/Users/ada/trunk" },
	],
	dropped: 0,
};

function unreached(reason: string, why = "why"): Recent {
	return { kind: "unreached", reason, why } as Recent;
}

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

	it("says how many of its entries were left out", () => {
		expect(
			standingOf(m5p, { ...sharing, dropped: 2 }, NOW_MINUTE),
		).toMatchObject({ advice: "2 entries it listed were left out" });
	});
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

describe("what the picker lists", () => {
	const recents = [{ name: "trunk", path: "/Users/me/trunk" }];

	it("lists the recent repositories alone where there are no Macs", () => {
		expect(
			pickerItems({ kind: "all" }, "", recents, { kind: "no_tailscale" }, {}),
		).toEqual([{ kind: "local", repo: recents[0] }]);
	});

	it("lists the Macs below the recent repositories", () => {
		const macs = { kind: "listed", macs: [m5p, uscca], https: true } as const;

		expect(pickerItems({ kind: "all" }, "", recents, macs, {})).toEqual([
			{ kind: "section", label: "Recent" },
			{ kind: "local", repo: recents[0] },
			{ kind: "section", label: "Machines" },
			{ kind: "mac", mac: m5p },
			{ kind: "mac", mac: uscca },
		]);
	});

	it("says why under Machines where it lists none", () => {
		expect(
			pickerItems({ kind: "all" }, "", recents, { kind: "tagged" }, {}),
		).toEqual([
			{ kind: "section", label: "Recent" },
			{ kind: "local", repo: recents[0] },
			{ kind: "section", label: "Machines" },
			{
				kind: "notice",
				text: "This Mac is tagged in Tailscale, so no Mac is its own",
			},
		]);
	});

	it("filters the Macs by the search as it filters the repositories", () => {
		const macs = { kind: "listed", macs: [m5p, uscca], https: true } as const;

		expect(pickerItems({ kind: "all" }, "usc", recents, macs, {})).toEqual([
			{ kind: "section", label: "Machines" },
			{ kind: "mac", mac: uscca },
		]);
	});

	it("lists a sharing Mac's recent repositories once it is chosen", () => {
		expect(
			pickerItems({ kind: "machine", machine: "m5p" }, "tru", recents, null, {
				m5p: sharing,
			}),
		).toEqual([
			{ kind: "section", label: "Recent on m5p" },
			{ kind: "there", repo: sharing.repositories[1] },
			{ kind: "browse", machine: "m5p" },
		]);
	});

	it("says so where a chosen Mac lists no repository", () => {
		const none: Recent = { kind: "sharing", repositories: [], dropped: 0 };

		expect(
			pickerItems({ kind: "machine", machine: "m5p" }, "", recents, null, {
				m5p: none,
			}),
		).toEqual([
			{ kind: "section", label: "Recent on m5p" },
			{ kind: "notice", text: "Trunk there has opened no repository yet" },
			{ kind: "browse", machine: "m5p" },
		]);
	});
});

describe("a Mac's folders", () => {
	const code: FolderThere = {
		kind: "listed",
		name: "tailnet://m5p/Users/ada/code",
		path: "/Users/ada/code",
		repository: false,
		entries: [
			entry("/Users/ada/code/.cache", { hidden: true }),
			entry("/Users/ada/code/trunk", { repository: true }),
			entry("/Users/ada/code/notes"),
		],
		dropped: 0,
	};

	function entry(path: string, is: Partial<EntryThere> = {}): EntryThere {
		return {
			name: `tailnet://m5p${path}`,
			path,
			repository: false,
			hidden: false,
			modified: 0,
			...is,
		};
	}

	it("lists a folder's subfolders in the order the Mac answered, below the way up, leaving out hidden ones", () => {
		expect(folderItems("", code, false)).toEqual([
			{ kind: "up", path: "/Users/ada" },
			{ kind: "entry", entry: code.entries[1] },
			{ kind: "entry", entry: code.entries[2] },
		]);
	});

	it("lists the hidden subfolders once they are shown", () => {
		expect(folderItems("", code, true)).toContainEqual({
			kind: "entry",
			entry: code.entries[0],
		});
	});

	it("filters the subfolders by name and leaves the way up out of a search", () => {
		expect(folderItems("TRU", code, false)).toEqual([
			{ kind: "entry", entry: code.entries[1] },
		]);
	});

	it("offers no way up from the root", () => {
		const root: FolderThere = { ...code, path: "/", entries: [] };

		expect(folderItems("", root, false)).not.toContainEqual(
			expect.objectContaining({ kind: "up" }),
		);
	});

	it("offers first to open the folder itself where it is a repository", () => {
		const trunk: FolderThere = {
			...code,
			name: "tailnet://m5p/Users/ada/code/trunk",
			path: "/Users/ada/code/trunk",
			repository: true,
		};

		expect(folderItems("", trunk, false)[0]).toEqual({
			kind: "here",
			name: "tailnet://m5p/Users/ada/code/trunk",
		});
	});

	it.each([
		["/opt/src", "/opt/src"],
		["~/.t3/worktrees", "~/.t3/worktrees"],
		["~", "~"],
		["trunk/docs", "/Users/ada/code/trunk/docs"],
		["  /opt  ", "/opt"],
	])("goes to the path %j that is typed, as %j", (typed, path) => {
		expect(folderItems(typed, code, false)).toEqual([{ kind: "go", path }]);
	});

	it("goes to a path typed while the folder is still being listed", () => {
		expect(folderItems("/opt", undefined, false)).toEqual([
			{ kind: "go", path: "/opt" },
		]);
	});

	it("says it is listing while the Mac has not answered", () => {
		expect(folderItems("", undefined, false)).toEqual([
			{ kind: "notice", text: "Listing folders…" },
		]);
	});

	it("lists nothing for a folder it could not list, which the failure says", () => {
		expect(folderItems("", { kind: "failed", why: "gone" }, false)).toEqual([]);
	});

	it.each([
		["1 hidden folder. ⌘⇧. shows it", [entry("/x/.a", { hidden: true })]],
		[
			"2 hidden folders. ⌘⇧. shows them",
			[entry("/x/.a", { hidden: true }), entry("/x/.b", { hidden: true })],
		],
		["No folders here", []],
	])("says %j where an empty search lists no subfolder", (text, entries) => {
		const folder: FolderThere = { ...code, path: "/x", entries };

		expect(folderItems("", folder, false)).toContainEqual({
			kind: "notice",
			text,
		});
	});

	it("says how many subfolders were left out", () => {
		expect(folderItems("", { ...code, dropped: 2 }, false)).toContainEqual({
			kind: "notice",
			text: "2 entries it listed were left out",
		});
	});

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
			failedWith({ code: "machine_unreachable", message: "No route" }),
			failedWith("it broke"),
		]).toEqual([
			{ kind: "failed", why: "No route" },
			{ kind: "failed", why: "it broke" },
		]);
	});

	it("says nothing went wrong with a listed folder or one still being listed", () => {
		expect([folderFailure(code), folderFailure(undefined)]).toEqual([
			null,
			null,
		]);
	});

	it.each<[string, FolderThere | undefined, string | undefined, unknown]>([
		[
			"a folder under home goes up",
			code,
			"/Users/ada",
			{ kind: "up", path: "/Users/ada" },
		],
		[
			"home goes back to the Mac",
			{ ...code, path: "/Users/ada" },
			"/Users/ada",
			{ kind: "machine" },
		],
		[
			"the root goes back to the Mac",
			{ ...code, path: "/" },
			"/Users/ada",
			{ kind: "machine" },
		],
		[
			"a folder outside home goes up",
			{ ...code, path: "/opt" },
			"/Users/ada",
			{ kind: "up", path: "/" },
		],
		[
			"a folder it could not list goes back to the Mac",
			{ kind: "failed", why: "x" },
			"/Users/ada",
			{ kind: "machine" },
		],
		[
			"a folder still being listed goes back to the Mac",
			undefined,
			undefined,
			{ kind: "machine" },
		],
	])("on the way back, %s", (_, folder, home, way) => {
		expect(wayBack(folder, home)).toEqual(way);
	});

	it.each([
		["/Users/ada", "~"],
		["/Users/ada/.t3/worktrees", "~/.t3/worktrees"],
		["/Users/adam", "/Users/adam"],
		["/opt", "/opt"],
	])("shows %j as %j under the home /Users/ada", (path, shown) => {
		expect(shownPath(path, "/Users/ada")).toBe(shown);
	});
});

describe("what the picker calls its search field and list", () => {
	it.each([
		[
			{ kind: "all" },
			"Search recent repositories",
			"Search recent repositories",
			"Recent repositories",
		],
		[
			{ kind: "machine", machine: "m5p" },
			"Search m5p",
			"Search m5p",
			"Recent repositories on m5p",
		],
		[
			{ kind: "folder", machine: "m5p", asked: null },
			"Search folders on m5p",
			"Filter, or type a path",
			"Folders in ~/code on m5p",
		],
	] as const)(
		"names the search field and list for %j",
		(view, search, placeholder, list) => {
			expect(viewLabels(view, "~/code")).toEqual({ search, placeholder, list });
		},
	);
});
