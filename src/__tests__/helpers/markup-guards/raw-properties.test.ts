import { describe, expect, it } from "vitest";
import { rawProperties } from "./raw-properties.js";

describe(rawProperties, () => {
	it.each([
		[".row { --inset: 6px; }", "--inset: 6px"],
		[
			".row { --inset: calc(var(--u) + 3px); }",
			"--inset: calc(var(--u) + 3px)",
		],
		[
			".row {\n\t--inset: max(\n\t\tvar(--u),\n\t\t1.5rem\n\t);\n}",
			"--inset: max( var(--u), 1.5rem )",
		],
	])("finds the length written in %s", (css, offence) => {
		expect(rawProperties(css)).toEqual([offence]);
	});

	it.each([
		".row { --inset: var(--space-2); }",
		".row { --inset: calc(3 * var(--u) / 2); }",
		".row { --half: calc((100cqi - var(--between)) / 2); }",
		".row { --gutter: 1.6em; }",
		".row { width: 1px; }",
	])("leaves %s", (css) => {
		expect(rawProperties(css)).toEqual([]);
	});
});
