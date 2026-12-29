import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { hedgedTitles } from "./hedged-titles.js";

describe(hedgedTitles, () => {
	it.each([
		["hopes", 'it("should save the file", () => {});', "should save the file"],
		[
			"ends as a sentence",
			'it("saves the file.", () => {});',
			"saves the file.",
		],
		["says nothing", 'it("works", () => {});', "works"],
		[
			"hopes in each of its rows",
			'it.each([1])("should save %s", () => {});',
			"should save %s",
		],
		[
			"hopes in the name of a group",
			'describe("what should happen", () => {});',
			"what should happen",
		],
	])("names a title that %s", (_, source, title) => {
		expect(hedgedTitles([codeFile("save.test.ts", { source })])).toEqual([
			`save.test.ts:1: ${title}`,
		]);
	});

	it.each([
		["says what happens", 'it("saves the file", () => {});'],
		["ends in a file's name", 'it("reads a.b", () => {});'],
		["is no title", 'say("should save");'],
	])("passes text that %s", (_, source) => {
		expect(hedgedTitles([codeFile("save.test.ts", { source })])).toEqual([]);
	});
});
