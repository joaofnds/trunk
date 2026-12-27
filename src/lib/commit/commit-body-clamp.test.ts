import { describe, expect, it } from "vitest";
import {
	BODY_CLAMP_LINES,
	bodyOverflows,
	LONGEST_WHOLE_BODY,
} from "./commit-body-clamp.js";

describe(bodyOverflows, () => {
	it("is false for a body with no text", () => {
		expect(bodyOverflows(null, undefined)).toBe(false);
		expect(bodyOverflows("", undefined)).toBe(false);
	});

	it("is false for a body the clamp would hide only a few lines of", () => {
		expect(bodyOverflows("a paragraph", BODY_CLAMP_LINES + 2)).toBe(false);
	});

	it("is false for the longest body shown whole", () => {
		const body = Array.from(
			{ length: LONGEST_WHOLE_BODY },
			(_, i) => `line ${i}`,
		).join("\n");
		expect(bodyOverflows(body, undefined)).toBe(false);
	});

	it("is true one line past the longest body shown whole", () => {
		const body = Array.from(
			{ length: LONGEST_WHOLE_BODY + 1 },
			(_, i) => `line ${i}`,
		).join("\n");
		expect(bodyOverflows(body, undefined)).toBe(true);
	});

	it("uses the rendered height when the same paragraph wraps at a narrower width", () => {
		const paragraph = "Review the queued changes. ".repeat(12);
		expect(bodyOverflows(paragraph, 24)).toBe(true);
		expect(bodyOverflows(paragraph, 7)).toBe(false);
	});

	it("is false for a short single-line body", () => {
		expect(bodyOverflows("a one line body", undefined)).toBe(false);
	});
});
