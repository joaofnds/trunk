import { describe, expect, it } from "vitest";
import { boxlessTooltips } from "./boxless-tooltips.js";

describe(boxlessTooltips, () => {
	it.each([
		['<b data-tooltip="Why" class="contents">x</b>', ["<b> at line 1"]],
		[
			'<b data-tooltip="Why" class={["contents", on && "p-1"]} />',
			["<b> at line 1"],
		],
		['<b data-tooltip="Why" class="inline-flex">x</b>', []],
		['<b data-tooltip="Why">x</b>', []],
		['<b class="contents">x</b>', []],
	])("finds a tooltip on an element with no box in %s", (markup, offences) => {
		expect(boxlessTooltips(markup)).toEqual(offences);
	});
});
