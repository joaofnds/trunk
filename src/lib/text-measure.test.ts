import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import {
	INSTALLED_FAMILY,
	stubTextWidth,
} from "../__tests__/helpers/text-canvas.js";
import {
	measureTextWidth,
	resetCache,
	type TextFont,
	truncateMiddle,
} from "./text-measure.js";

const FONT: TextFont = { family: "sans", weight: 400, sizePx: 12 };
const CODE_FONT: TextFont = { family: "mono", weight: 400, sizePx: 12 };

/** Mock measure function: each char = 7px width */
const mockMeasure = (text: string): number => text.length * 7;

/** Draws the page in this family for the rest of the test. */
function drawIn(token: "--font-sans" | "--font-mono", family: string): void {
	document.documentElement.style.setProperty(token, family);
	onTestFinished(() => {
		document.documentElement.style.removeProperty(token);
	});
}

describe("measureTextWidth", () => {
	beforeEach(resetCache);

	it("measures the text", () => {
		expect(measureTextWidth("hello", FONT)).toBe(stubTextWidth("hello"));
	});

	it("measures in a font the user installed", () => {
		drawIn("--font-sans", `"${INSTALLED_FAMILY}", sans-serif`);

		expect(measureTextWidth("hello", FONT)).toBe(2 * stubTextWidth("hello"));
	});

	it("measures code in the page's code family", () => {
		drawIn("--font-mono", `"${INSTALLED_FAMILY}", monospace`);

		expect(measureTextWidth("hello", CODE_FONT)).toBe(
			2 * stubTextWidth("hello"),
		);
		expect(measureTextWidth("hello", FONT)).toBe(stubTextWidth("hello"));
	});

	it("keeps the widths it measured until they are dropped", () => {
		measureTextWidth("hello", FONT);

		drawIn("--font-sans", `"${INSTALLED_FAMILY}", sans-serif`);

		expect(measureTextWidth("hello", FONT)).toBe(stubTextWidth("hello"));
	});

	it("measures in the page's new family once the old widths are dropped", () => {
		measureTextWidth("hello", FONT);
		drawIn("--font-sans", `"${INSTALLED_FAMILY}", sans-serif`);

		resetCache();

		expect(measureTextWidth("hello", FONT)).toBe(2 * stubTextWidth("hello"));
	});
});

describe("truncateMiddle", () => {
	it("returns full text when it fits within maxWidth", () => {
		const result = truncateMiddle("hi", 100, FONT, mockMeasure);
		expect(result.text).toBe("hi");
		expect(result.width).toBe(14);
	});

	it("cuts the middle out, keeping the head and the tail", () => {
		const result = truncateMiddle("abcdef", 35, FONT, mockMeasure);

		expect(result).toEqual({ text: "ab…ef", width: 35 });
	});

	it("gives the tail the odd character, since it tells names apart", () => {
		const result = truncateMiddle("abcdef", 30, FONT, mockMeasure);

		expect(result).toEqual({ text: "a…ef", width: 28 });
	});

	it("never splits a character written in two code units", () => {
		const result = truncateMiddle("🍎🍏🍐🍊", 42, FONT, mockMeasure);

		expect(result).toEqual({ text: "🍎…🍊", width: 35 });
	});

	it('returns just "…" when the ellipsis fits but no character beside it does', () => {
		// "…" = 7px fits in 10px; one char + ellipsis = 14px does not
		const result = truncateMiddle("abcdef", 10, FONT, mockMeasure);
		expect(result).toEqual({ text: "…", width: 7 });
	});

	// Returning the ellipsis anyway drew text wider than the room it was given,
	// which in a ref pill painted past the capsule.
	it.each([5, 0])(
		"returns nothing when not even the ellipsis fits in %ipx",
		(maxWidth) => {
			const result = truncateMiddle("abcdef", maxWidth, FONT, mockMeasure);
			expect(result).toEqual({ text: "", width: 0 });
		},
	);

	it("handles empty string", () => {
		const result = truncateMiddle("", 100, FONT, mockMeasure);
		expect(result.text).toBe("");
		expect(result.width).toBe(0);
	});

	it("handles single-character input that fits", () => {
		const result = truncateMiddle("a", 100, FONT, mockMeasure);
		expect(result.text).toBe("a");
		expect(result.width).toBe(7);
	});
});
