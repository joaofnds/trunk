import { describe, expect, it } from "vitest";
import { disabledFades } from "./disabled-fades.js";

describe(disabledFades, () => {
	it.each([
		"disabled:opacity-50",
		"aria-disabled:opacity-50",
		"disabled:hover:opacity-50",
		"group-disabled:opacity-50",
	])("finds %s", (word) => {
		expect(disabledFades(`<button class="flex ${word}"></button>`)).toEqual([
			word,
		]);
	});

	it.each(["opacity-50", "disabled:text-text-disabled", "hover:opacity-50"])(
		"leaves %s, which fades no disabled control",
		(word) => {
			expect(disabledFades(`<button class="${word}"></button>`)).toEqual([]);
		},
	);
});
