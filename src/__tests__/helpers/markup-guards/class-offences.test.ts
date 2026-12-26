import { describe, expect, it } from "vitest";
import { classOffences } from "./class-offences.js";

describe(classOffences, () => {
	it.each([
		['<b class="flex text-sm"></b>', "text-sm"],
		["<b class:selcted={on}></b>", "class:selcted"],
		[
			'<b class="text-[11px]"></b>',
			"text-[11px] (an arbitrary value; declare a token)",
		],
		[
			'<b class="h-(--row-h)"></b>',
			"h-(--row-h) (an arbitrary value; declare a token)",
		],
		[
			'<b class="nowhere-{kind}"></b>',
			'nowhere-{…} (no declared class starts with "nowhere-")',
		],
	])("finds a class nothing vouches for in %s", (markup, offence) => {
		expect(classOffences(markup)).toEqual([offence]);
	});

	it.each(["z-10", "z-1000", "-z-10", "hover:z-50"])(
		"finds %s, a layer known only by its number",
		(word) => {
			expect(classOffences(`<b class="${word}"></b>`)).toEqual([
				`${word} (a layer; read a --layer-* token)`,
			]);
		},
	);

	it.each([
		'<b class="z-1 -z-1 z-toast"></b>',
		'<b class="group group/head peer"></b>',
		'<b class="flex text-body"></b>',
		'<b class="own-look"></b><style>.own-look { display: flex; }</style>',
		'<b class="markdown-body"></b>',
	])("leaves %s, whose classes a sheet or the theme draws", (markup) => {
		expect(classOffences(markup)).toEqual([]);
	});
});
