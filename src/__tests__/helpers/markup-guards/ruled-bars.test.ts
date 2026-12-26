import { describe, expect, it } from "vitest";
import { borderedBarRules, borderedBars } from "./ruled-bars.js";

describe(borderedBars, () => {
	it.each([
		[
			'<div class="h-bar border-b border-border"></div>',
			"<div> h-bar border-b at line 1",
		],
		[
			'<div class="min-h-bar border-t border-border"></div>',
			"<div> min-h-bar border-t at line 1",
		],
		[
			'<p>Files</p>\n<div class="h-topbar" class:border-b={scrolled}></div>',
			"<div> h-topbar border-b at line 2",
		],
		[
			'<script>\nconst HEAD = "h-row border-y-2";\n</script>\n<div class={HEAD}></div>',
			"<div> h-row border-y-2 at line 4",
		],
	])(
		"finds the rule that takes a pixel of the bar in %s",
		(source, offence) => {
			expect(borderedBars(source)).toEqual([offence]);
		},
	);

	it.each([
		'<div class="h-bar shadow-hairline"></div>',
		'<div class="h-banded-lg border-b border-border"></div>',
		'<div class="p-2 border-b border-border"></div>',
		'<div class="h-bar border-border"></div>',
		'<div class="box-content h-topbar border-b border-border"></div>',
	])("leaves %s", (source) => {
		expect(borderedBars(source)).toEqual([]);
	});
});

describe(borderedBarRules, () => {
	it.each([
		[
			".head {\n\theight: var(--bar-h);\n\tborder-bottom: 1px solid var(--color-border);\n}",
			".head",
		],
		[
			"@media print {\n\t.row { min-height: var(--row-h); border-block-start: 2px solid var(--line); }\n}",
			".row",
		],
		[
			".hunk { border-top: 1px solid var(--line); height: var(--diff-hunk-header-height); }",
			".hunk",
		],
	])("finds the rule that takes a pixel of the bar in %s", (css, selector) => {
		expect(borderedBarRules(css)).toEqual([selector]);
	});

	it.each([
		".head { height: var(--bar-h); box-shadow: var(--shadow-hairline); }",
		".head { height: var(--bar-h); border-bottom: 0; }",
		".head { height: var(--banded-lg-h); border-bottom: 1px solid var(--line); }",
		".head { box-sizing: content-box; height: var(--bar-h); border-bottom: 1px solid var(--line); }",
		".head { height: var(--bar-h); }\n.note { border-bottom: 1px solid var(--line); }",
		".frame { border-bottom: 1px solid var(--line); padding: var(--space-1); }",
	])("leaves %s", (css) => {
		expect(borderedBarRules(css)).toEqual([]);
	});
});
