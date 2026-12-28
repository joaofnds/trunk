import { describe, expect, it } from "vitest";
import { shownStash } from "./shown-stash.js";

describe(shownStash, () => {
	it.each([
		["the branch it was made on", "On main: try the cache", "try the cache"],
		["a branch in a folder", "On feature/ui: dark theme", "dark theme"],
		["no branch at all", "On (no branch): bisecting", "bisecting"],
		["colons of its own", "On main: fix: the parser", "fix: the parser"],
	])("drops what git put before the user's words: %s", (_, name, shown) => {
		expect(shownStash(name)).toBe(shown);
	});

	it.each([
		["git named it itself", "WIP on main: b3554ed fix: critical hotpatch"],
		["it was stored under words of its own", "On the way: half a parser"],
		["nothing would be left", "On main: "],
	])("keeps the whole name when %s", (_, name) => {
		expect(shownStash(name)).toBe(name);
	});
});
