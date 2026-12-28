import { describe, expect, it } from "vitest";
import { handSetBars } from "./hand-set-bars.js";

describe(handSetBars, () => {
	it.each([
		[
			'<div class="h-bar px-1 shadow-hairline">Notes</div>',
			["<div> px-1 at line 1"],
		],
		[
			'<header\n\tclass={["flex min-h-bar shadow-hairline", wide ? "pl-3 pr-1" : "pl-2"]}\n></header>',
			["<header> pl-3 pr-1 pl-2 at line 1"],
		],
	])("finds the insets a bar sets by hand in %s", (source, offences) => {
		expect(handSetBars(source)).toEqual(offences);
	});

	it.each([
		"<PaneBar>Notes</PaneBar>",
		'<div class="h-bar shadow-hairline"><Row variant="title">Notes</Row></div>',
		'<p class="min-h-bar px-4 shadow-hairline-top">Keys</p>',
		'<div class="px-3 shadow-hairline">Reading the version</div>',
	])("leaves %s", (source) => {
		expect(handSetBars(source)).toEqual([]);
	});
});
