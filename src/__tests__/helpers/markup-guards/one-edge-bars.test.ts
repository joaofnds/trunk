import { describe, expect, it } from "vitest";
import { oneEdgeClasses, oneEdgeRules } from "./one-edge-bars.js";

describe(oneEdgeRules, () => {
	it.each([
		[
			".row { box-shadow: inset 2px 0 0 var(--color-accent); }",
			["inset 2px 0 var(--color-accent) at line 1"],
		],
		[
			".tab {\n\tbox-shadow:\n\t\tinset 0 -1px 0 var(--color-border),\n\t\tinset 0 -2px 0 var(--color-warning);\n}",
			["inset 0 -2px var(--color-warning) at line 4"],
		],
		[
			".list { box-shadow: inset 2px 0 var(--color-accent); }",
			["inset 2px 0 var(--color-accent) at line 1"],
		],
		[
			'<div style:box-shadow="inset 3px 0 0 {isMerge ? "var(--color-banner-warning-border)" : "var(--color-banner-info-border)"}"></div>',
			[
				'inset 3px 0 {isMerge ? "var(--color-banner-warning-border)" : "var(--color-banner-info-border)"} at line 1',
			],
		],
		[
			".row-focused {\n\tborder-left: 2px solid var(--color-accent-alt);\n}",
			["border-left var(--color-accent-alt) at line 2"],
		],
		[
			".added { border-inline-start-color: var(--color-success); }",
			["border-inline-start-color var(--color-success) at line 1"],
		],
	])("finds the one-edge bar a stylesheet draws in %s", (source, offences) => {
		expect(oneEdgeRules(source)).toEqual(offences);
	});

	it.each([
		".field { box-shadow: inset 0 0 0 1px var(--color-accent); }",
		".bar { box-shadow: inset 0 -1px 0 var(--color-border); }",
		".card { box-shadow: 0 1px 2px var(--color-backdrop); }",
		".row { outline: 2px solid var(--color-accent); }",
		".pill { border: 1px solid var(--color-accent-border); }",
		".cell { border-left: 1px solid var(--color-border); }",
		".range {\n\tbox-shadow:\n\t\tinset 1px 0 0 var(--color-accent-border),\n\t\tinset -1px 0 0 var(--color-accent-border);\n}",
		".range-first {\n\tbox-shadow:\n\t\tinset 1px 0 0 var(--color-accent-border),\n\t\tinset -1px 0 0 var(--color-accent-border),\n\t\tinset 0 1px 0 var(--color-accent-border);\n}",
	])("leaves %s, which marks no state along one edge", (source) => {
		expect(oneEdgeRules(source)).toEqual([]);
	});
});

describe(oneEdgeClasses, () => {
	it.each([
		[
			'<button class="border-b-2 border-transparent aria-selected:border-accent">Tab</button>',
			["<button> border-b-2 border-accent at line 1"],
		],
		[
			'<script>\nconst ROW = "border-l-2 border-warning";\n</script>\n\n<div class={ROW}></div>',
			["<div> border-l-2 border-warning at line 5"],
		],
		[
			'<div class="border-l" class:border-accent={on}></div>',
			["<div> border-l border-accent at line 1"],
		],
	])("finds the one-edge bar markup draws in %s", (source, offences) => {
		expect(oneEdgeClasses(source)).toEqual(offences);
	});

	it.each([
		'<div class="border border-accent"></div>',
		'<div class="border-b border-border"></div>',
		'<div class="ring-1 ring-inset ring-warning"></div>',
	])("leaves %s, which marks no state along one edge", (source) => {
		expect(oneEdgeClasses(source)).toEqual([]);
	});
});
