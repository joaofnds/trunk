import { describe, expect, it } from "vitest";
import { handSetType } from "./hand-set-type.js";

describe(handSetType, () => {
	it.each([
		[
			"<b\n\tstyle:font-weight={isHead ? 700 : 500}></b>",
			["<b> style:font-weight at line 1"],
		],
		[
			'<p></p>\n<b style:font-size="{size}px"></b>',
			["<b> style:font-size at line 2"],
		],
	])("finds the size or weight set by hand in %s", (source, offences) => {
		expect(handSetType(source)).toEqual(offences);
	});

	it.each([
		'<b class="text-small font-semibold"></b>',
		"<b style:font-family={stack}></b>",
		'<b style:line-height="{HEIGHT}px"></b>',
	])("leaves %s, which takes its size and weight from the theme", (source) => {
		expect(handSetType(source)).toEqual([]);
	});
});
