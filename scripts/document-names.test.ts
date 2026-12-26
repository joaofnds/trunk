import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { namesIn, wordsInCode } from "./document-names.js";
import { currentDocuments } from "./document-paths.js";
import foreignNames from "./foreign-names.json" with { type: "json" };

const foreign = Object.values(foreignNames).flat();
const words = wordsInCode();
const documents = currentDocuments().map((path) => ({
	path,
	names: namesIn(readFileSync(path, "utf8")),
}));

describe("a document kept current", () => {
	it.each(documents)("$path quotes only names the code has", ({ names }) => {
		const known = new Set([...words, ...foreign]);

		expect(names.filter((name) => !known.has(name))).toEqual([]);
	});
});

describe("the names that belong to another program", () => {
	it.each(foreign)("still need %s, which a document quotes", (name) => {
		const quoted = new Set(documents.flatMap(({ names }) => names));

		expect(quoted.has(name)).toBe(true);
	});

	it.each(foreign)("hold %s, which the code lacks", (name) => {
		expect(words.has(name)).toBe(false);
	});
});

describe("the names a text quotes", () => {
	it.each([
		["a function", "`safeInvoke()`", ["safeInvoke"]],
		["a function with its arguments", "`openAt(path)`", ["openAt"]],
		["each part of a path", "`FileDiff::read_one`", ["FileDiff", "read_one"]],
	])("include %s", (_, text, names) => {
		expect(namesIn(text)).toEqual(names);
	});

	it.each([
		["a plain word", "`blame`"],
		["a command", "`git fetch --all`"],
		["a name outside quotes", "safeInvoke"],
		["a block of code", "```ts\n`safeInvoke`\n```"],
	])("leave out %s", (_, text) => {
		expect(namesIn(text)).toEqual([]);
	});
});
