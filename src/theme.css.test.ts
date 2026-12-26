import { describe, expect, it } from "vitest";
import { DeclaredTokens } from "./__tests__/helpers/declared-tokens.js";
import { stylesOf } from "./__tests__/helpers/markup-guards/source-files.js";

const tokens = new DeclaredTokens("tokens.css");
const theme = new DeclaredTokens("theme.css");

describe("syntax colors", () => {
	const OKLCH = /^oklch\(([\d.]+) (.+)\)$/;

	it.each(tokens.names("--color-syn-"))(
		"changes only the lightness of %s on highlighted words",
		(name) => {
			const word = name.replace("--color-", "--color-word-");

			const [, lightness, hue] = tokens.valueOf(name)?.match(OKLCH) ?? [];
			const [, wordLightness, wordHue] =
				tokens.valueOf(word)?.match(OKLCH) ?? [];

			expect(hue).toBeDefined();
			expect(wordHue).toBe(hue);
			expect(Number(wordLightness)).toBeGreaterThan(Number(lightness));
		},
	);
});

describe("theme.css", () => {
	it("declares the theme inline, so a utility reads the token directly", () => {
		expect(stylesOf("theme.css")).toMatch(/^@theme inline \{$/m);
	});

	it("keeps the tokens out of any cascade layer, so the theme's self-referencing root block loses to them", () => {
		expect(stylesOf("tokens.css")).not.toMatch(/@layer/);
	});

	it("writes no literal, only a var() over a token", () => {
		const literals = theme
			.entries()
			.filter(([, value]) => !/^var\(--[\w-]+\)$/.test(value));

		expect(literals).toEqual([]);
	});

	it("maps every color role", () => {
		expect(theme.entries("--color-")).toEqual(
			tokens.names("--color-").map((role) => [role, `var(${role})`]),
		);
	});

	it("maps every spacing step and every chrome height into the spacing namespace", () => {
		const lengths = [
			...tokens.names("--space-"),
			...tokens.names().filter((name) => /-h$|^--target-min$/.test(name)),
		];

		const mapped = theme.entries("--spacing-").map(([, value]) => value);

		expect(mapped).toEqual(
			expect.arrayContaining(lengths.map((name) => `var(${name})`)),
		);
	});

	it("maps every text step with its line height", () => {
		expect(theme.entries("--text-")).toEqual(
			tokens.names("--text-").map((step) => [step, `var(${step})`]),
		);
	});

	it("maps every layer", () => {
		const mapped = theme.entries("--z-index-").map(([, value]) => value);

		expect(mapped).toEqual(
			tokens.names("--layer-").map((layer) => `var(${layer})`),
		);
	});

	it.each([
		...tokens.names("--weight-"),
		...tokens.names("--font-"),
		...tokens.names("--leading-"),
		...tokens.names("--tracking-"),
		...tokens.names("--shadow-").filter((name) => !/-\d$/.test(name)),
		...tokens.names("--animate-"),
	])("maps a theme key onto %s", (token) => {
		const key = token.replace(/^--weight-/, "--font-weight-");

		expect(theme.valueOf(key)).toBe(`var(${token})`);
	});

	it("gives every transition the motion tokens' duration and curve", () => {
		expect(theme.valueOf("--default-transition-duration")).toBe(
			"var(--duration-fast)",
		);
		expect(theme.valueOf("--default-transition-timing-function")).toBe(
			"var(--ease-standard)",
		);
	});
});
