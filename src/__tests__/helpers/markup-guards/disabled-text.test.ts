import { describe, expect, it } from "vitest";
import { disabledText } from "./disabled-text.js";

describe(disabledText, () => {
	it.each([
		['<b class="text-text-disabled">3</b>', "<b> at line 1"],
		["<b class:text-text-disabled={!on}>3</b>", "<b> at line 1"],
		["<b class={on ? 'p-2' : 'text-text-disabled'}>3</b>", "<b> at line 1"],
	])("finds %s, live text in the disabled color", (markup, offence) => {
		expect(disabledText(markup)).toEqual([offence]);
	});

	it.each([
		'<b class="text-text-disabled" aria-hidden="true">·</b>',
		'<b class="disabled:text-text-disabled">3</b>',
		'<b class="text-text-subtle">3</b>',
	])("leaves %s, which is no text to read or is disabled", (markup) => {
		expect(disabledText(markup)).toEqual([]);
	});
});
