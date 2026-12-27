import { describe, expect, it } from "vitest";
import { scrollingCuts } from "./scrolling-cuts.js";

describe(scrollingCuts, () => {
	it.each([
		[
			"around the text",
			'<div class="overflow-hidden"><p data-prose>x</p></div>',
			["<div> overflow-hidden at line 1"],
		],
		[
			"on the text",
			'<p data-prose class="overflow-y-hidden">x</p>',
			["<p> overflow-y-hidden at line 1"],
		],
		[
			"inside the text",
			'<p data-code-line><b class="overflow-hidden">x</b></p>',
			["<b> overflow-hidden at line 1"],
		],
		[
			"by a rule",
			'<div class="cut"><p data-prose>x</p></div>\n<style>\n.cut { max-height: 1lh; overflow: hidden; }\n</style>',
			["<div> cut at line 1"],
		],
	])("finds a box that hides selectable text %s", (_, markup, offences) => {
		expect(scrollingCuts(markup)).toEqual(offences);
	});

	it.each([
		["clips it", '<div class="overflow-clip"><p data-prose>x</p></div>'],
		[
			"clips it by a rule",
			'<div class="cut"><p data-prose>x</p></div>\n<style>\n.cut { overflow: clip; }\n</style>',
		],
		[
			"scrolls it with a bar",
			'<div class="overflow-y-auto"><p data-prose>x</p></div>',
		],
		["holds no selectable text", '<div class="overflow-hidden">x</div>'],
		[
			"is only named beside a hiding rule",
			'<div class="pane"><p data-prose>x</p></div>\n<style>\n.pane .label { overflow: hidden; }\n</style>',
		],
	])("leaves a box that %s", (_, markup) => {
		expect(scrollingCuts(markup)).toEqual([]);
	});
});
