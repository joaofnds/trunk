import { describe, expect, it } from "vitest";
import { isolatedFrontCuts, strayFrontCuts } from "./front-cuts.js";

describe(strayFrontCuts, () => {
	it.each([
		[".folder { direction: rtl; }", [".folder"]],
		[".folder, .leaf { overflow: hidden; direction: rtl }", [".folder, .leaf"]],
		[
			"@container (width < 10em) { .tab > :first-child { direction: rtl; } }",
			[".tab > :first-child"],
		],
		[".cut-front { direction: rtl; }", []],
		[".folder { direction: ltr; }", []],
		[".folder { flex-direction: row; }", []],
	])("finds the text turned to be cut at its start in %s", (css, selectors) => {
		expect(strayFrontCuts(css)).toEqual(selectors);
	});
});

describe(isolatedFrontCuts, () => {
	it.each([
		[
			'<b class="cut-front"><bdi>{folder}</bdi></b>',
			["<b> cut-front around <bdi> at line 1"],
		],
		[
			'<b class="cut-front">{#if folder}<i><bdi>{folder}</bdi></i>{/if}</b>',
			["<b> cut-front around <bdi> at line 1"],
		],
		['<b dir="rtl" class="truncate">{folder}</b>', ["<b> dir=rtl at line 1"]],
		['<b class="cut-front">{folder}</b>', []],
		['<b class="truncate"><bdi>{name}</bdi></b>', []],
		['<b dir="ltr">{name}</b>', []],
	])("finds the ellipsis WebKit misplaces in %s", (markup, offences) => {
		expect(isolatedFrontCuts(markup)).toEqual(offences);
	});
});
