import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { Palette } from "./palette.js";

const PALETTE = new Palette(`
	:root {
		/* --ink: oklch(0.1 0.1 10) was too dark */
		--ink: oklch(0.8 0.1 40);
		--veil: oklch(0.2 0.02 80 / 0.5);
		--color-text: var(--ink);
		--color-tint: color-mix(
			in oklch,
			var(--ink) 25%,
			transparent
		);
		--color-blend: color-mix(in oklch, var(--ink) 50%, oklch(0.4 0.2 40));
		--opacity-dimmed: 0.8;
	}
`);

describe(Palette, () => {
	describe("color", () => {
		it("follows a token to the color it stands for", () => {
			expect(PALETTE.color("--color-text")).toEqual({
				lightness: 0.8,
				chroma: 0.1,
				hue: 40,
				alpha: 1,
			});
		});

		it("reads a token inside var()", () => {
			expect(PALETTE.color("var(--color-text)")).toEqual(
				PALETTE.color("--ink"),
			);
		});

		it("reads the alpha a color states", () => {
			expect(PALETTE.color("--veil").alpha).toBe(0.5);
		});

		it("fades a color mixed with transparent", () => {
			expect(PALETTE.color("--color-tint")).toEqual({
				...PALETTE.color("--ink"),
				alpha: 0.25,
			});
		});

		it("mixes two solid colors", () => {
			const blend = PALETTE.color("--color-blend");

			expect(blend.lightness).toBeCloseTo(0.6);
			expect(blend.chroma).toBeCloseTo(0.15);
		});

		it.each(["--missing", "var(--missing)"])(
			"refuses %s, a token nothing declares",
			(expression) => {
				expect(() => PALETTE.color(expression)).toThrow(
					"--missing is not declared",
				);
			},
		);

		it.each([
			"red",
			"rgb(0 0 0)",
			"color-mix(in srgb, var(--ink) 5%, transparent)",
			"color-mix(in oklch, var(--veil) 5%, var(--ink))",
		])("refuses %s, which it cannot work out", (expression) => {
			expect(() => PALETTE.color(expression)).toThrow(
				`cannot work out ${expression}`,
			);
		});
	});

	describe("number", () => {
		it("gives a token that holds a plain number", () => {
			expect(PALETTE.number("--opacity-dimmed")).toBe(0.8);
			expect(PALETTE.number("var(--opacity-dimmed)")).toBe(0.8);
		});

		it("refuses a token that holds anything else", () => {
			expect(() => PALETTE.number("--ink")).toThrow("--ink is not a number");
		});
	});
});

describe("src/tokens.css", () => {
	const tokens = new Palette(readFileSync("src/tokens.css", "utf8"));

	it.each(["--color-selection", "--color-selection-inactive"])(
		"keeps %s translucent, since WebKit darkens an opaque selection",
		(fill) => {
			expect(tokens.color(fill).alpha).toBeLessThan(1);
		},
	);
});
