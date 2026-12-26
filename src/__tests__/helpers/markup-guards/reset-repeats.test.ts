import { describe, expect, it } from "vitest";
import { resetRepeats } from "./reset-repeats.js";

describe(resetRepeats, () => {
	it.each(["m-0", "px-0", "border-0", "border-none", "list-none"])(
		"finds %s",
		(word) => {
			expect(resetRepeats(`<ul class="flex ${word}"></ul>`)).toEqual([word]);
		},
	);

	it.each(["m-1", "gap-0", "hover:p-0", "border", "inset-0"])(
		"leaves %s, which the reset does not set",
		(word) => {
			expect(resetRepeats(`<ul class="${word}"></ul>`)).toEqual([]);
		},
	);
});
