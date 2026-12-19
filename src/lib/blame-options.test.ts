import { describe, expect, it } from "vitest";
import {
	type BlameOptions,
	blameOptionEntries,
	storedBlameOptions,
} from "./blame-options.js";

describe("storedBlameOptions", () => {
	it("reads each repository's options", () => {
		const stored = {
			"/a": { ignoreLists: { configured: false, root: true } },
			"/b": { ignoreLists: { configured: true, root: false } },
		};

		expect(storedBlameOptions(stored)).toEqual(stored);
	});

	it("gives an option the store holds no answer for its default", () => {
		const stored = { "/a": { ignoreLists: { configured: "no" } } };

		expect(storedBlameOptions(stored)).toEqual({
			"/a": { ignoreLists: { configured: true, root: false } },
		});
	});

	it("leaves out a repository whose options are no record", () => {
		const stored = {
			"/a": "off",
			"/b": { ignoreLists: { configured: false, root: false } },
		};

		expect(storedBlameOptions(stored)).toEqual({
			"/b": { ignoreLists: { configured: false, root: false } },
		});
	});

	it("reads no options from a store that holds no record", () => {
		expect(storedBlameOptions(["/a"])).toEqual({});
	});
});

describe("blameOptionEntries", () => {
	const GIT: BlameOptions = { ignoreLists: { configured: true, root: false } };

	it("offers to leave out the lists git's configuration names", () => {
		const offered = { configured: true, root: false };

		expect(blameOptionEntries(offered, GIT)).toEqual([
			{
				text: "Skip commits listed in blame.ignoreRevsFile",
				checked: true,
				chosen: { ignoreLists: { configured: false, root: false } },
			},
		]);
	});

	it("offers to apply a root list no configuration names", () => {
		const offered = { configured: false, root: true };

		expect(blameOptionEntries(offered, GIT)).toEqual([
			{
				text: "Skip commits listed in .git-blame-ignore-revs",
				checked: false,
				chosen: { ignoreLists: { configured: true, root: true } },
			},
		]);
	});

	it("offers nothing where the repository has no list", () => {
		const offered = { configured: false, root: false };

		expect(blameOptionEntries(offered, GIT)).toEqual([]);
	});
});
