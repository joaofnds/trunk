import { describe, expect, it } from "vitest";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import type { EntryThere, FolderThere } from "../command-replies.js";
import { folderName } from "../path.js";
import {
	completion,
	type FieldPath,
	fieldItems,
	fieldPath,
	fieldValueFor,
	shownPath,
} from "./recent-picker-folder.js";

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

	it.each([
		["/Users/ada", "~"],
		["/Users/ada/.t3/worktrees", "~/.t3/worktrees"],
		["/Users/adam", "/Users/adam"],
		["/opt", "/opt"],
	])("shows %j as %j under the home /Users/ada", (path, shown) => {
		expect(shownPath({ path, home: "/Users/ada" })).toBe(shown);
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
			runOnPlatform("MacIntel");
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
		expect(fieldValueFor({ path, home })).toBe(value);
	});

	it("completes a subfolder to its path, to list it", () => {
		expect(
			completion("~/.t3/wo", entry("/Users/ada/.t3/worktrees"), { home }),
		).toBe("~/.t3/worktrees/");
	});

	it("completes a repository to its name, for Enter to open it", () => {
		expect(
			completion("/Users/ada/code/tr", entry("/Users/ada/code/trunk", true), {
				home,
			}),
		).toBe("/Users/ada/code/trunk");
	});

	it.each([
		["~", entry("/Users/ada/dotfiles", true), "~/dotfiles"],
		["/", entry("/opt", true), "/opt"],
	])(
		"completes a repository in %j, keeping the folder the field names",
		(value, repository, completed) => {
			expect(completion(value, repository, { home })).toBe(completed);
		},
	);
});
