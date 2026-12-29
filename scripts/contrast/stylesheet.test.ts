import { describe, expect, it } from "vitest";
import { Stylesheet, topLevelEntries } from "./stylesheet.js";

describe(topLevelEntries, () => {
	it("splits at the commas outside parentheses", () => {
		expect(topLevelEntries("in oklch, var(--a) 5%, mix(b, c)")).toEqual([
			"in oklch",
			"var(--a) 5%",
			"mix(b, c)",
		]);
	});
});

describe(Stylesheet, () => {
	const sheet = new Stylesheet(`
			.row { color: var(--first); outline-color: var(--ring); }
			.row,
			:is(.cell, .head) {
				color: color-mix(
					in oklch,
					var(--second) 5%,
					transparent
				);
			}
			@media print { .leaf { color: var(--ink); } }
	`);

	it("gives the last value a selector sets, on one line", () => {
		expect(sheet.rule(".row").valueOf("color")).toBe(
			"color-mix( in oklch, var(--second) 5%, transparent )",
		);
	});

	it("tells a property from one whose name ends the same", () => {
		expect(sheet.rule(".row").valueOf("outline-color")).toBe("var(--ring)");
	});

	it("finds a selector that holds commas of its own", () => {
		expect(sheet.rule(":is(.cell, .head)").valueOf("color")).toContain(
			"--second",
		);
	});

	it("finds a rule inside another", () => {
		expect(sheet.rule(".leaf").valueOf("color")).toBe("var(--ink)");
	});

	it("refuses a selector or property the sheet does not hold", () => {
		expect(() => sheet.rule(".row").valueOf("fill")).toThrow(
			".row sets no fill",
		);
	});
});
