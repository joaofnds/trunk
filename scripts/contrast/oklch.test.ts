import { describe, expect, it } from "vitest";
import {
	contrastRatio,
	faded,
	mixed,
	type Oklch,
	over,
	srgbOf,
} from "./oklch.js";

const BLACK: Oklch = { lightness: 0, chroma: 0, hue: 0, alpha: 1 };
const WHITE: Oklch = { lightness: 1, chroma: 0, hue: 0, alpha: 1 };

describe("srgbOf", () => {
	it("gives the color a browser paints", () => {
		const red = { lightness: 0.628, chroma: 0.2577, hue: 29.23, alpha: 1 };

		expect(srgbOf(red)).toEqual([1, 0, 0]);
	});

	it("holds a color outside sRGB to its edge", () => {
		const green = { lightness: 0.9, chroma: 0.4, hue: 145, alpha: 1 };

		expect(srgbOf(green)).toEqual([0, 1, 0]);
	});
});

describe("contrastRatio", () => {
	it("is 21 between black and white, in either order", () => {
		expect(contrastRatio(srgbOf(BLACK), srgbOf(WHITE))).toBeCloseTo(21);
		expect(contrastRatio(srgbOf(WHITE), srgbOf(BLACK))).toBeCloseTo(21);
	});

	it("is 4.54 between white and #767676, the lightest gray AA allows on it", () => {
		const gray = 0x76 / 255;

		expect(contrastRatio([gray, gray, gray], [1, 1, 1])).toBeCloseTo(4.54);
	});
});

describe("over", () => {
	it("shows the color below through a translucent one", () => {
		expect(over(faded(WHITE, 0.25), [0, 0, 0])).toEqual([0.25, 0.25, 0.25]);
	});
});

describe("mixed", () => {
	it("mixes lightness and chroma by their shares", () => {
		const mix = mixed(
			{ lightness: 0.8, chroma: 0.1, hue: 40, alpha: 1 },
			{ lightness: 0.2, chroma: 0.2, hue: 40, alpha: 1 },
			0.75,
		);

		expect(mix.lightness).toBeCloseTo(0.65);
		expect(mix.chroma).toBeCloseTo(0.125);
	});

	it.each([
		{ from: 350, to: 30, half: 10 },
		{ from: 30, to: 350, half: 10 },
		{ from: 40, to: 80, half: 60 },
	])(
		"turns the hue the short way round, from $from to $to",
		({ from, to, half }) => {
			const mix = mixed(
				{ lightness: 0.5, chroma: 0.1, hue: from, alpha: 1 },
				{ lightness: 0.5, chroma: 0.1, hue: to, alpha: 1 },
				0.5,
			);

			expect(mix.hue).toBeCloseTo(half);
		},
	);
});
