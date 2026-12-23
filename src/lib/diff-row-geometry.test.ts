import { describe, expect, it } from "vitest";
import { SplitRowGeometry } from "./diff-row-geometry.js";

const metrics = { charWidthPx: 9, lineHeightPx: 18, monospace: true };

describe("SplitRowGeometry", () => {
	it("pans each side as far as that side's own widest line", () => {
		const geometry = new SplitRowGeometry(
			{ columns: [27, 5], gutterChars: 2, markerChars: 3 },
			false,
		);

		// Each side's gutter, marker column and widest line at 9px, and the
		// half's 28px of chrome.
		expect(geometry.maxLeftPx(metrics)).toBe((2 + 3 + 27) * 9 + 28);
		expect(geometry.maxRightPx(metrics)).toBe((2 + 3 + 5) * 9 + 28);
	});

	it("widens the content by the wider side", () => {
		const geometry = new SplitRowGeometry(
			{ columns: [27, 5], gutterChars: 2, markerChars: 3 },
			false,
		);

		expect(geometry.contentWidth(metrics)).toBe(
			`calc(${(2 + 3 + 27) * 9 + 28}px + 50cqi)`,
		);
	});
});
