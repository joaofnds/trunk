import { describe, expect, it } from "vitest";
import { accentStateClasses, accentStateRules } from "./accent-states.js";

describe(accentStateClasses, () => {
	it.each([
		[
			'<button class="hover:bg-accent hover:text-on-accent">Item</button>',
			[
				"<button> hover:bg-accent at line 1",
				"<button> hover:text-on-accent at line 1",
			],
		],
		[
			'<script>\nconst PRESSED = "enabled:aria-pressed:bg-accent-bg";\n</script>\n\n<button class={PRESSED}></button>',
			["<button> enabled:aria-pressed:bg-accent-bg at line 5"],
		],
		[
			'<div role="option" class="aria-selected:border-accent-border"></div>',
			["<div> aria-selected:border-accent-border at line 1"],
		],
	])(
		"finds the accent markup paints a hover or a selection in %s",
		(source, offences) => {
			expect(accentStateClasses(source)).toEqual(offences);
		},
	);

	it.each([
		'<button class="focus-visible:outline-accent hover:bg-hover"></button>',
		'<span class="text-accent"></span>',
		'<button class="hover:text-text-strong aria-selected:bg-selected-row"></button>',
	])("leaves %s, which keeps the accent off hover and selection", (source) => {
		expect(accentStateClasses(source)).toEqual([]);
	});
});

describe(accentStateRules, () => {
	it.each([
		[
			".item:hover { background: var(--color-accent); }",
			[".item:hover var(--color-accent) at line 1"],
		],
		[
			'.row[aria-selected="true"] {\n\tcolor: var(--color-accent-strong);\n}',
			['.row[aria-selected="true"] var(--color-accent-strong) at line 2'],
		],
		[
			".diff-line.in-selection::before { background: var(--color-accent-bg); }",
			[".diff-line.in-selection::before var(--color-accent-bg) at line 1"],
		],
		[
			".card-cursor {\n\tborder-color: var(--color-accent);\n}",
			[".card-cursor var(--color-accent) at line 2"],
		],
	])(
		"finds the accent a stylesheet paints a hover or a selection in %s",
		(source, offences) => {
			expect(accentStateRules(source)).toEqual(offences);
		},
	);

	it.each([
		".item:focus-visible { outline: 2px solid var(--color-accent); }",
		".radio[data-checked] { border-color: var(--color-accent); }",
		".find-match { background-color: var(--color-accent); }",
	])("leaves %s, which keeps the accent off hover and selection", (source) => {
		expect(accentStateRules(source)).toEqual([]);
	});
});
