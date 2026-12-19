import { describe, expect, it } from "vitest";
import {
	detectionEntries,
	GIT_BLAME_OPTIONS,
	ignoreListEntries,
	storedBlameOptions,
} from "./blame-options.js";
import type { Detection } from "./line-author.js";

const PLAIN: Detection = {
	ignoreWhitespace: false,
	moves: false,
	copies: false,
};

describe("storedBlameOptions", () => {
	it("reads each repository's options", () => {
		const stored = {
			"/a": {
				ignoreLists: { configured: false, root: true },
				detection: { ignoreWhitespace: true, moves: false, copies: true },
			},
			"/b": GIT_BLAME_OPTIONS,
		};

		expect(storedBlameOptions(stored)).toEqual(stored);
	});

	it("gives an option the store holds no answer for its default", () => {
		const stored = {
			"/a": { ignoreLists: { configured: "no" }, detection: { moves: true } },
		};

		expect(storedBlameOptions(stored)).toEqual({
			"/a": {
				ignoreLists: { configured: true, root: false },
				detection: { ignoreWhitespace: false, moves: true, copies: false },
			},
		});
	});

	it("leaves out a repository whose options are no record", () => {
		const stored = { "/a": "off", "/b": GIT_BLAME_OPTIONS };

		expect(storedBlameOptions(stored)).toEqual({ "/b": GIT_BLAME_OPTIONS });
	});

	it("reads no options from a store that holds no record", () => {
		expect(storedBlameOptions(["/a"])).toEqual({});
	});
});

describe("detectionEntries", () => {
	it("offers to ignore whitespace and detect moved and copied lines", () => {
		const lists = GIT_BLAME_OPTIONS.ignoreLists;

		expect(detectionEntries(GIT_BLAME_OPTIONS)).toEqual([
			{
				text: "Ignore whitespace",
				checked: false,
				enabled: true,
				chosen: {
					ignoreLists: lists,
					detection: { ...PLAIN, ignoreWhitespace: true },
				},
			},
			{
				text: "Detect lines moved within the file",
				checked: false,
				enabled: true,
				chosen: { ignoreLists: lists, detection: { ...PLAIN, moves: true } },
			},
			{
				text: "Detect lines moved or copied from other files",
				checked: false,
				enabled: true,
				chosen: { ignoreLists: lists, detection: { ...PLAIN, copies: true } },
			},
		]);
	});

	it("holds moves within the file detected while copies are, as git detects both", () => {
		const options = {
			...GIT_BLAME_OPTIONS,
			detection: { ...PLAIN, copies: true },
		};

		const [, moves] = detectionEntries(options);

		expect([moves?.checked, moves?.enabled]).toEqual([true, false]);
	});
});

describe("ignoreListEntries", () => {
	const DETECTION = GIT_BLAME_OPTIONS.detection;

	it("offers to leave out the lists git's configuration names", () => {
		const offered = { configured: true, root: false };

		expect(ignoreListEntries(offered, GIT_BLAME_OPTIONS)).toEqual([
			{
				text: "Skip commits listed in blame.ignoreRevsFile",
				checked: true,
				enabled: true,
				chosen: {
					ignoreLists: { configured: false, root: false },
					detection: DETECTION,
				},
			},
		]);
	});

	it("offers to apply a root list no configuration names", () => {
		const offered = { configured: false, root: true };

		expect(ignoreListEntries(offered, GIT_BLAME_OPTIONS)).toEqual([
			{
				text: "Skip commits listed in .git-blame-ignore-revs",
				checked: false,
				enabled: true,
				chosen: {
					ignoreLists: { configured: true, root: true },
					detection: DETECTION,
				},
			},
		]);
	});

	it("offers nothing where the repository has no list", () => {
		const offered = { configured: false, root: false };

		expect(ignoreListEntries(offered, GIT_BLAME_OPTIONS)).toEqual([]);
	});
});
