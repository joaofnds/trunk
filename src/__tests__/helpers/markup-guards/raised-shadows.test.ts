import { describe, expect, it } from "vitest";
import { raisedShadows } from "./raised-shadows.js";

describe(raisedShadows, () => {
	it.each([
		['<div class="rounded shadow-lg">', ["shadow-lg at line 1"]],
		[
			'<script>\nconst PANEL = "border shadow-md";\n</script>',
			["shadow-md at line 2"],
		],
		[
			"<style>\n.menu {\n\tbox-shadow: var(--shadow-md);\n}\n</style>",
			["var(--shadow-md) at line 3"],
		],
		[
			"<style>\n.panel {\n\tbox-shadow: var(--shadow-2);\n}\n</style>",
			["var(--shadow-2) at line 3"],
		],
	])("finds the raised shadow drawn by hand in %s", (source, offences) => {
		expect(raisedShadows(source)).toEqual(offences);
	});

	it.each([
		'<Popover role="menu" />',
		'<div class="shadow-sm shadow-hairline shadow-field">',
		"<!-- a shadow-lg once drew this -->",
		"<style>\n/* var(--shadow-md) */\n.bar { box-shadow: var(--shadow-sm); }\n</style>",
	])("leaves %s, which raises nothing over the app", (source) => {
		expect(raisedShadows(source)).toEqual([]);
	});
});
