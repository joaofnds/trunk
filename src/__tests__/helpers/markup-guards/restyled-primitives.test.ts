import { describe, expect, it } from "vitest";
import {
	restyledPrimitives,
	unlayeredRestyles,
} from "./restyled-primitives.js";

describe(restyledPrimitives, () => {
	it.each([
		[
			"<style>\n.a > :global(textarea) { color: red; }\n</style>",
			".a > :global(textarea) sets color at line 2",
		],
		[
			"<style>\n.a :global(input) {\n\tfont-size: 1px;\n\tline-height: 2;\n}\n</style>",
			[
				".a :global(input) sets font-size at line 2",
				".a :global(input) sets line-height at line 2",
			],
		],
		[
			"<style>\n.a > :global(textarea)::placeholder { opacity: 1; }\n</style>",
			".a > :global(textarea)::placeholder sets opacity at line 2",
		],
		[
			"<style>\n@media (forced-colors: none) {\n\t.a > :global(textarea[data-p]) { caret-color: red; }\n}\n</style>",
			".a > :global(textarea[data-p]) sets caret-color at line 3",
		],
		[
			"<style>\n.a > :global(button) { box-shadow: none; }\n</style>",
			".a > :global(button) sets box-shadow at line 2",
		],
	])(
		"finds %s, a rule restyling what a primitive draws",
		(markup, offences) => {
			expect(restyledPrimitives(markup)).toEqual([offences].flat());
		},
	);

	it.each([
		"<style>\n.a > :global(textarea) { max-height: 60vh; grid-area: 1 / 1; padding: 0; }\n</style>",
		"<style>\n.a:has(:global(input)) { color: red; }\n</style>",
		"<style>\n.a :global(p) { color: red; }\n</style>",
		"<style>\n.a { color: red; }\n</style>",
		"<p>No style</p>",
	])("leaves %s, which places a box or styles its own", (markup) => {
		expect(restyledPrimitives(markup)).toEqual([]);
	});
});

describe(unlayeredRestyles, () => {
	it.each([
		[
			"input::placeholder,\ntextarea::placeholder {\n\topacity: 1;\n}",
			"input::placeholder, textarea::placeholder sets opacity at line 1",
		],
		[
			"@media (forced-colors: none) {\n\ttextarea { font-size: 1px; }\n}",
			"textarea sets font-size at line 2",
		],
	])(
		"finds %s, a global rule outside a layer restyling what a primitive draws",
		(css, offence) => {
			expect(unlayeredRestyles(css)).toEqual([offence]);
		},
	);

	it.each([
		"@layer base {\n\tinput::placeholder { color: red; }\n}",
		":where(.a :not(input, textarea))::selection { color: red; }",
		'.md li input[type="checkbox"] { margin-right: 1px; }',
		'.md li:has(> input[type="checkbox"]) { list-style: none; }',
		".a { color: red; }",
	])(
		"leaves %s, a default under the utilities or no primitive's look",
		(css) => {
			expect(unlayeredRestyles(css)).toEqual([]);
		},
	);
});
