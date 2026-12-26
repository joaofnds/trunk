import { describe, expect, it } from "vitest";
import {
	movesWithoutReducedForm,
	ungatedTransitions,
} from "./ungated-motion.js";

describe(ungatedTransitions, () => {
	it.each([
		[
			'<a class="opacity-0 transition-opacity"></a>',
			["opacity-0 transition-opacity at line 1"],
		],
		[
			'<script>\nconst LOOKS = {\n\ton: "transition-colors motion-reduce:transition-none",\n\toff: "transition",\n};\n</script>',
			["transition at line 4"],
		],
	])(
		"finds the class that moves whatever the user asked in %s",
		(source, offences) => {
			expect(ungatedTransitions(source)).toEqual(offences);
		},
	);

	it.each([
		'<a class="transition-colors motion-reduce:transition-none"></a>',
		"<div transition:fly={{ y: 8 }}></div>",
		"<style>.a { transition: none; }</style>",
		"<!-- a transition-colors once drew this -->",
	])("leaves %s, which holds still or is no class", (source) => {
		expect(ungatedTransitions(source)).toEqual([]);
	});
});

describe(movesWithoutReducedForm, () => {
	it.each([
		[".a { transition: opacity var(--duration-fast); }", true],
		[".a { animation: flash var(--duration-fast); }", true],
		[
			".a { transition: opacity var(--duration-fast); }\n@media (prefers-reduced-motion: reduce) { .a { transition: none; } }",
			false,
		],
		[".a { transition: none; }", false],
		[".a { --transition: 1; }", false],
	])("reads whether %s forgets reduced motion", (css, forgets) => {
		expect(movesWithoutReducedForm(css)).toBe(forgets);
	});
});
