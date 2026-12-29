import { describe, expect, it } from "vitest";
import { drawPageIn } from "../__tests__/helpers/page-fonts.js";
import { zoomPageTo } from "../__tests__/helpers/page-zoom.js";
import {
	drawnApart,
	drawnAsOne,
	INSTALLED_FAMILY,
	sevenPerCharacter,
	stubTextWidth,
} from "../__tests__/helpers/text-canvas.js";
import {
	cutMiddle,
	measureTextWidth,
	type TextFont,
	truncateMiddle,
} from "./text-measure.js";

const FONT: TextFont = { family: "sans", weight: "regular", step: "callout" };
const CODE_FONT: TextFont = {
	family: "mono",
	weight: "regular",
	step: "callout",
};

describe(measureTextWidth, () => {
	it("measures the text", () => {
		expect(measureTextWidth("hello", FONT)).toBe(stubTextWidth("hello"));
	});

	it.each([
		{ kind: "a hyphen", name: "fix-login-page" },
		{ kind: "an ellipsis", name: "fix…page" },
	])("kerns nothing after $kind, as a page draws it", ({ name }) => {
		expect(measureTextWidth(name, FONT)).toBe(stubTextWidth(name));
	});

	it("measures in a font the user installed", async () => {
		await drawPageIn({ interface: INSTALLED_FAMILY });

		expect(measureTextWidth("hello", FONT)).toBe(2 * stubTextWidth("hello"));
	});

	it("measures code in the monospace font", async () => {
		await drawPageIn({ monospace: INSTALLED_FAMILY });

		expect(measureTextWidth("hello", CODE_FONT)).toBe(
			2 * stubTextWidth("hello"),
		);
		expect(measureTextWidth("hello", FONT)).toBe(stubTextWidth("hello"));
	});

	it("measures text again once the page draws it in another font", async () => {
		measureTextWidth("hello", FONT);

		await drawPageIn({ interface: INSTALLED_FAMILY });

		expect(measureTextWidth("hello", FONT)).toBe(2 * stubTextWidth("hello"));
	});

	it("measures text at the size the zoom draws it, where small letters stand wider apart", async () => {
		measureTextWidth("hello", FONT);

		await zoomPageTo(0.5);

		expect(measureTextWidth("hello", FONT)).toBe(2 * stubTextWidth("hello"));
	});

	it("measures text inside a drawing at its own size, which the zoom only scales", async () => {
		await zoomPageTo(0.5);

		expect(measureTextWidth("hello", { ...FONT, insideSvg: true })).toBe(
			stubTextWidth("hello"),
		);
	});
});

describe(cutMiddle, () => {
	it("keeps text that fits whole", () => {
		expect(cutMiddle("abcdef", 42, drawnAsOne)).toEqual({
			head: "abcdef",
			hidden: "",
			tail: "",
		});
	});

	it("hides the letters in the middle that leave no room for an ellipsis", () => {
		expect(cutMiddle("abcdef", 35, drawnAsOne)).toEqual({
			head: "ab",
			hidden: "cd",
			tail: "ef",
		});
	});

	it("hides a letter more where the pieces drawn apart take more room than one text", () => {
		expect(cutMiddle("abcdef", 35, drawnApart)).toEqual({
			head: "a",
			hidden: "bcd",
			tail: "ef",
		});
	});

	it("hides all of the text where no letter fits beside the ellipsis", () => {
		expect(cutMiddle("abcdef", 7, drawnAsOne)).toEqual({
			head: "",
			hidden: "abcdef",
			tail: "",
		});
	});
});

describe(truncateMiddle, () => {
	it("returns full text when it fits within maxWidth", () => {
		const result = truncateMiddle("hi", 100, FONT, sevenPerCharacter);
		expect(result.text).toBe("hi");
		expect(result.width).toBe(14);
	});

	it("cuts the middle out, keeping the head and the tail", () => {
		const result = truncateMiddle("abcdef", 35, FONT, sevenPerCharacter);

		expect(result).toEqual({ text: "ab…ef", width: 35 });
	});

	it("gives the tail the odd character, since it tells names apart", () => {
		const result = truncateMiddle("abcdef", 30, FONT, sevenPerCharacter);

		expect(result).toEqual({ text: "a…ef", width: 28 });
	});

	it("never splits a character written in two code units", () => {
		const result = truncateMiddle("🍎🍏🍐🍊", 42, FONT, sevenPerCharacter);

		expect(result).toEqual({ text: "🍎…🍊", width: 35 });
	});

	it('returns just "…" when the ellipsis fits but no character beside it does', () => {
		const result = truncateMiddle("abcdef", 10, FONT, sevenPerCharacter);
		expect(result).toEqual({ text: "…", width: 7 });
	});

	it.each([5, 0])(
		"returns nothing when not even the ellipsis fits in %ipx",
		(maxWidth) => {
			const result = truncateMiddle(
				"abcdef",
				maxWidth,
				FONT,
				sevenPerCharacter,
			);
			expect(result).toEqual({ text: "", width: 0 });
		},
	);

	it("handles empty string", () => {
		const result = truncateMiddle("", 100, FONT, sevenPerCharacter);
		expect(result.text).toBe("");
		expect(result.width).toBe(0);
	});

	it("handles single-character input that fits", () => {
		const result = truncateMiddle("a", 100, FONT, sevenPerCharacter);
		expect(result.text).toBe("a");
		expect(result.width).toBe(7);
	});
});
