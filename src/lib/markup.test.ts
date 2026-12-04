import { describe, expect, it } from "vitest";
import { aMarkup } from "../__tests__/helpers/markup.js";
import { type Markup, markup } from "./markup.js";

describe("markup", () => {
	it("reads the markup a Markup holds", () => {
		expect(markup(aMarkup("<p>hi</p>"))).toBe("<p>hi</p>");
	});

	describe("when what arrived is no Markup", () => {
		it.each([
			["null", null],
			["nothing", undefined],
			["a bare string", "<img src=x onerror=alert(1)>"],
			["a number", 7],
			["an object with no markup", {}],
			["an object whose markup is no text", { markup: 7 }],
		])("injects nothing for %s", (_, arrived) => {
			expect(markup(arrived as unknown as Markup)).toBe("");
		});
	});
});
