import { describe, expect, it } from "vitest";
import type {
	EntryThere,
	FolderThere,
	Mac,
	Macs,
	Recent,
} from "./command-replies.js";
import {
	completion,
	type FieldPath,
	failedWith,
	fieldItems,
	fieldPath,
	fieldValueFor,
	folderFailure,
	macsNotice,
	pickerItems,
	shownPath,
	standingOf,
	viewLabels,
} from "./machines-picker.js";
import { folderName } from "./path.js";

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
	const asSaved = (path: string) => path;

	it("lists the recent repositories alone where there are no Macs", () => {
		expect(
			pickerItems(
				{ kind: "all" },
				"",
				recents,
				asSaved,
				{ kind: "no_tailscale" },
				{},
			),
		).toEqual([{ kind: "local", repo: recents[0], marks: [] }]);
	});

	it("lists the Macs below the recent repositories", () => {
		const macs: Macs = { kind: "listed", macs: [m5p, uscca], https: true };

		expect(
			pickerItems({ kind: "all" }, "", recents, asSaved, macs, {}),
		).toEqual([
			{ kind: "section", label: "Recent" },
			{ kind: "local", repo: recents[0], marks: [] },
			{ kind: "section", label: "Machines" },
			{ kind: "mac", mac: m5p },
			{ kind: "mac", mac: uscca },
		]);
	});

	it("says why under Machines where it lists none", () => {
		expect(
			pickerItems(
				{ kind: "all" },
				"",
				recents,
				asSaved,
				{ kind: "tagged" },
				{},
			),
		).toEqual([
			{ kind: "section", label: "Recent" },
			{ kind: "local", repo: recents[0], marks: [] },
			{ kind: "section", label: "Machines" },
			{
				kind: "notice",
				text: "This Mac is tagged in Tailscale, so no Mac is its own",
			},
		]);
	});

	it("filters the Macs by the search as it filters the repositories", () => {
		const macs: Macs = { kind: "listed", macs: [m5p, uscca], https: true };

		expect(
			pickerItems({ kind: "all" }, "usc", recents, asSaved, macs, {}),
		).toEqual([
			{ kind: "section", label: "Machines" },
			{ kind: "mac", mac: uscca },
		]);
	});

	it("lists a sharing Mac's recent repositories once it is chosen", () => {
		expect(
			pickerItems(
				{ kind: "machine", machine: "m5p" },
				"tru",
				recents,
				asSaved,
				null,
				{
					m5p: sharing,
				},
			),
		).toEqual([
			{ kind: "section", label: "Recent on m5p" },
			{ kind: "there", repo: sharing.repositories[1], marks: [11, 12, 13] },
			{ kind: "browse", machine: "m5p" },
		]);
	});

	it("matches the recent repositories fuzzily on the path it shows, and marks the letters", () => {
		const lms = { name: "api", path: "/Users/me/code/livefire/lms/api" };
		const fromHome = (path: string) => path.replace("/Users/me", "~");

		expect(
			pickerItems(
				{ kind: "all" },
				"lf api",
				[...recents, lms],
				fromHome,
				null,
				{},
			),
		).toEqual([{ kind: "local", repo: lms, marks: [7, 11, 20, 21, 22] }]);
	});

	it("matches a chosen Mac's recent repositories fuzzily, and marks the letters", () => {
		expect(
			pickerItems(
				{ kind: "machine", machine: "m5p" },
				"atls",
				recents,
				asSaved,
				null,
				{
					m5p: sharing,
				},
			),
		).toEqual([
			{ kind: "section", label: "Recent on m5p" },
			{ kind: "there", repo: sharing.repositories[0], marks: [11, 12, 13, 15] },
			{ kind: "browse", machine: "m5p" },
		]);
	});

	it("says so where a chosen Mac lists no repository", () => {
		const none: Recent = { kind: "sharing", repositories: [], dropped: 0 };

		expect(
			pickerItems(
				{ kind: "machine", machine: "m5p" },
				"",
				recents,
				asSaved,
				null,
				{
					m5p: none,
				},
			),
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

	it.each([
		["/Users/ada", "~"],
		["/Users/ada/.t3/worktrees", "~/.t3/worktrees"],
		["/Users/adam", "/Users/adam"],
		["/opt", "/opt"],
	])("shows %j as %j under the home /Users/ada", (path, shown) => {
		expect(shownPath(path, "/Users/ada")).toBe(shown);
	});

	describe("as the path in the field lists them", () => {
		const inCode = { folder: "~/code", filter: "" };

		function filtered(filter: string): FieldPath {
			return { folder: "~/code", filter };
		}

		it("lists the subfolders in the order the Mac answered, below the way up, leaving out hidden ones", () => {
			expect(fieldItems(inCode, code, false)).toEqual([
				{ kind: "up", path: "/Users/ada" },
				{ kind: "entry", entry: code.entries[1], marks: [] },
				{ kind: "entry", entry: code.entries[2], marks: [] },
			]);
		});

		it("lists the hidden subfolders once they are shown", () => {
			expect(fieldItems(inCode, code, true)).toContainEqual({
				kind: "entry",
				entry: code.entries[0],
				marks: [],
			});
		});

		it("lists the hidden subfolders once the filter starts with a dot", () => {
			expect(fieldItems(filtered(".c"), code, false)).toEqual([
				{ kind: "entry", entry: code.entries[0], marks: [0, 1] },
			]);
		});

		it("matches the letters of the filter in order, marks them, and leaves the way up out", () => {
			expect(fieldItems(filtered("tk"), code, false)).toEqual([
				{ kind: "entry", entry: code.entries[1], marks: [0, 4] },
			]);
		});

		it("leaves the hidden folders out of a filter that starts with a letter", () => {
			expect(fieldItems(filtered("e"), code, false)).toEqual([
				{ kind: "entry", entry: code.entries[2], marks: [3] },
			]);
		});

		it("ranks the name the filter spells first, then the names it starts, newest first", () => {
			const folder: FolderThere = {
				...code,
				entries: [
					entry("/Users/ada/code/x-trunk", { modified: 4 }),
					entry("/Users/ada/code/trunk-old", { modified: 1 }),
					entry("/Users/ada/code/trunk-flash", { modified: 3 }),
					entry("/Users/ada/code/trunk", { modified: 2 }),
				],
			};

			expect(
				fieldItems(filtered("trunk"), folder, false).map((item) =>
					item.kind === "entry" ? folderName(item.entry.path) : item.kind,
				),
			).toEqual(["trunk", "trunk-flash", "trunk-old", "x-trunk"]);
		});

		it("offers no way up from the root", () => {
			const root: FolderThere = { ...code, path: "/", entries: [] };

			expect(
				fieldItems({ folder: "/", filter: "" }, root, false),
			).not.toContainEqual(expect.objectContaining({ kind: "up" }));
		});

		it("offers first to open the folder itself where it is a repository", () => {
			const trunk: FolderThere = {
				...code,
				name: "tailnet://m5p/Users/ada/code/trunk",
				path: "/Users/ada/code/trunk",
				repository: true,
			};

			expect(fieldItems(inCode, trunk, false)[0]).toEqual({
				kind: "here",
				name: "tailnet://m5p/Users/ada/code/trunk",
			});
		});

		it("says it is listing while the Mac has not answered", () => {
			expect(fieldItems(inCode, undefined, false)).toEqual([
				{ kind: "notice", text: "Listing folders…" },
			]);
		});

		it("lists nothing for a folder it could not list, which the failure says", () => {
			expect(
				fieldItems(inCode, { kind: "failed", why: "gone" }, false),
			).toEqual([]);
		});

		it("asks for a path where the field holds none", () => {
			expect(fieldItems(null, code, false)).toEqual([
				{ kind: "notice", text: "Type a path that starts with ~/ or /" },
			]);
		});

		it("says no subfolder matches the filter", () => {
			expect(fieldItems(filtered("zz"), code, false)).toEqual([
				{ kind: "notice", text: 'No folder matching "zz" in ~/code' },
			]);
		});

		it.each([
			[
				"1 hidden folder. Type . or press ⌘⇧. to show it",
				[entry("/x/.a", { hidden: true })],
			],
			[
				"2 hidden folders. Type . or press ⌘⇧. to show them",
				[entry("/x/.a", { hidden: true }), entry("/x/.b", { hidden: true })],
			],
			["No folders here", []],
		])("says %j where an empty filter lists no subfolder", (text, entries) => {
			const folder: FolderThere = { ...code, path: "/x", entries };

			expect(fieldItems(inCode, folder, false)).toContainEqual({
				kind: "notice",
				text,
			});
		});

		it("says how many subfolders were left out", () => {
			expect(fieldItems(inCode, { ...code, dropped: 2 }, false)).toContainEqual(
				{ kind: "notice", text: "2 entries it listed were left out" },
			);
		});
	});
});

describe("the path in a folder field", () => {
	it.each([
		["~/", { folder: "~", filter: "" }],
		["~", { folder: "~", filter: "" }],
		["~/.t3/wo", { folder: "~/.t3", filter: "wo" }],
		["~/.t3/worktrees/", { folder: "~/.t3/worktrees", filter: "" }],
		["/", { folder: "/", filter: "" }],
		["/op", { folder: "/", filter: "op" }],
		["/opt/src/", { folder: "/opt/src", filter: "" }],
	])("reads %j as the folder to list and what filters it", (typed, path) => {
		expect(fieldPath(typed)).toEqual(path);
	});

	it.each(["", "code", "code/trunk"])(
		"reads %j as no path, since it starts from neither home nor the root",
		(typed) => {
			expect(fieldPath(typed)).toBeNull();
		},
	);
});

describe("what the folder field holds next", () => {
	const home = "/Users/ada";

	function entry(path: string, repository = false): EntryThere {
		return {
			name: `tailnet://m5p${path}`,
			path,
			repository,
			hidden: false,
			modified: 0,
		};
	}

	it.each([
		["/Users/ada/.t3", "~/.t3/"],
		["/Users/ada", "~/"],
		["/Users", "/Users/"],
		["/", "/"],
	])("holds %j as %j once the picker goes into it", (path, value) => {
		expect(fieldValueFor(path, home)).toBe(value);
	});

	it("completes a subfolder to its path, to list it", () => {
		expect(
			completion("~/.t3/wo", entry("/Users/ada/.t3/worktrees"), home),
		).toBe("~/.t3/worktrees/");
	});

	it("completes a repository to its name, for Enter to open it", () => {
		expect(
			completion(
				"/Users/ada/code/tr",
				entry("/Users/ada/code/trunk", true),
				home,
			),
		).toBe("/Users/ada/code/trunk");
	});

	it.each([
		["~", entry("/Users/ada/dotfiles", true), "~/dotfiles"],
		["/", entry("/opt", true), "/opt"],
	])(
		"completes a repository in %j, keeping the folder the field names",
		(value, repository, completed) => {
			expect(completion(value, repository, home)).toBe(completed);
		},
	);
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
			{ kind: "folder", machine: "m5p" },
			"Search folders on m5p",
			"Type a path, like ~/code/",
			"Folders in ~/code on m5p",
		],
	] as const)(
		"names the search field and list for %j",
		(view, search, placeholder, list) => {
			expect(viewLabels(view, "~/code")).toEqual({ search, placeholder, list });
		},
	);
});
