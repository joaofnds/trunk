import { describe, expect, it } from "vitest";
import { staticStyleDirectives } from "./static-styles.js";

describe(staticStyleDirectives, () => {
	it("finds a directive whose value never changes", () => {
		expect(staticStyleDirectives('<b style:width="12px"></b>')).toEqual([
			"style:width",
		]);
	});

	it.each([
		"<b style:width={width}></b>",
		'<b style:width="{width}px"></b>',
		'<b style:--row-h="12px"></b>',
	])("leaves %s, which hands a value over", (markup) => {
		expect(staticStyleDirectives(markup)).toEqual([]);
	});
});
