import { describe, expect, it } from "vitest";
import { caretColors } from "./caret-colors.js";

describe(caretColors, () => {
	it.each([
		['<input class="caret-accent">', "caret-accent"],
		['<input class="focus:caret-accent">', "focus:caret-accent"],
		["<input class:caret-accent={on}>", "caret-accent"],
		["<input style:caret-color={tone}>", "style:caret-color"],
		["<input><style>input { caret-color: red; }</style>", "caret-color: red"],
	])("finds the caret colored in %s", (markup, offence) => {
		expect(caretColors(markup)).toEqual([offence]);
	});

	it.each([
		'<input class="caret-text">',
		"<input><style>input { caret-color: var(--color-text); }</style>",
		"<input style:color={tone}>",
	])("leaves %s, whose caret is the color of its text", (markup) => {
		expect(caretColors(markup)).toEqual([]);
	});
});
