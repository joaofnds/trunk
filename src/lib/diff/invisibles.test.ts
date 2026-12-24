import { describe, expect, it } from "vitest";
import { splitInvisibles, trailingWhitespaceStart } from "./invisibles.js";

describe("splitInvisibles", () => {
	const letter = (text: string) => ({
		text,
		glyph: "",
		isInvisible: false,
		isTrailing: false,
	});
	const blank = (text: string, glyph: string, isTrailing = false) => ({
		text,
		glyph,
		isInvisible: true,
		isTrailing,
	});

	it.each([
		{
			name: "a space as a middle dot",
			text: "a b",
			shown: blank(" ", "\u00B7"),
		},
		{ name: "a tab as an arrow", text: "a\tb", shown: blank("\t", "\u2192") },
		{
			name: "a run of spaces and tabs as one segment",
			text: "a \tb",
			shown: blank(" \t", "\u00B7\u2192"),
		},
	])("shows $name and keeps the real characters", ({ text, shown }) => {
		expect(splitInvisibles(text, text.length)).toEqual([
			letter("a"),
			shown,
			letter("b"),
		]);
	});

	it("marks only the blanks that trail the line", () => {
		expect(splitInvisibles("a b  ", 3)).toEqual([
			letter("a"),
			blank(" ", "\u00B7"),
			letter("b"),
			blank("  ", "\u00B7\u00B7", true),
		]);
	});

	it("marks every blank of a slice past where the trailing ones begin", () => {
		expect(splitInvisibles("  ", -3)).toEqual([
			blank("  ", "\u00B7\u00B7", true),
		]);
	});

	it("splits nothing out of empty text", () => {
		expect(splitInvisibles("", 0)).toEqual([]);
	});
});

describe("trailingWhitespaceStart", () => {
	it.each([
		{ name: "where trailing spaces begin", text: "hello   ", start: 5 },
		{ name: "where a trailing tab begins", text: "hello\t", start: 5 },
		{ name: "the end of text with no trailing blank", text: "hello", start: 5 },
		{ name: "the start of text that is all blank", text: "   ", start: 0 },
	])("is $name", ({ text, start }) => {
		expect(trailingWhitespaceStart(text)).toBe(start);
	});
});
