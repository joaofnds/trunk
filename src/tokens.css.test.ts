import { describe, expect, it } from "vitest";
import { DeclaredTokens } from "./__tests__/helpers/declared-tokens.js";
import {
	sourceOf,
	sources,
} from "./__tests__/helpers/markup-guards/source-files.js";
import {
	BAR_HEIGHT,
	CONTROL_SM_HEIGHT,
	ROW_HEIGHT,
	UNIT,
} from "./lib/chrome-heights.js";
import { FIXED_ROW_HEIGHTS } from "./lib/diff/diff-row-heights.js";
import { FAST_MS } from "./lib/motion-duration.js";
import { TEXT_STEPS, TEXT_WEIGHTS } from "./lib/type-scale.js";

const tokens = new DeclaredTokens("tokens.css");

describe("tokens.css lengths", () => {
	/* Named one by one, because the rule is that a length is on the scale and
	   these are the exceptions. An allowlist of prefixes would let a token
	   reintroduced under a new name, such as a second bar height, pass unread. */
	const OFF_SCALE = ["--u", "--radius-pill"];
	const LENGTH = /^(?:0|-?[\d.]+px|calc\([^,]*\))$/;
	const lengths = tokens
		.entries()
		.filter(([, value]) => LENGTH.test(value))
		.filter(([name]) => !OFF_SCALE.includes(name))
		.filter(([name]) => !name.startsWith("--text-"));

	it("states the unit the constants are built from", () => {
		expect(tokens.valueOf("--u")).toBe(`${UNIT}px`);
	});

	it("expresses every declared length as a whole number of units", () => {
		const onScale = /^(?:0|calc\(\d+ \* var\(--u\)(?: \+ 1px)?\))$/;

		expect(lengths.filter(([, value]) => !onScale.test(value))).toEqual([]);
	});

	it("declares no length token nothing reads", () => {
		const read = sources.map(sourceOf).join("\n");

		expect(lengths.filter(([name]) => !read.includes(`var(${name})`))).toEqual(
			[],
		);
	});

	it.each([
		{ token: "--bar-h", constant: BAR_HEIGHT },
		{ token: "--row-h", constant: ROW_HEIGHT },
		{ token: "--control-sm-h", constant: CONTROL_SM_HEIGHT },
	])("gives $token the height its constant assumes", ({ token, constant }) => {
		expect(tokens.unitsOf(token) * UNIT).toBe(constant);
	});

	it("gives the minimum hit target the 24px WCAG 2.2 asks for", () => {
		expect(tokens.unitsOf("--target-min") * UNIT).toBe(24);
	});

	it("uses the pane bar height for the diff's hunk headers", () => {
		expect(FIXED_ROW_HEIGHTS.hunkHeader).toBe(BAR_HEIGHT);
	});
});

describe("tokens.css motion", () => {
	it("runs a stylesheet's fast animation as long as a scripted one", () => {
		expect(tokens.valueOf("--duration-fast")).toBe(`${FAST_MS}ms`);
	});
});

describe("tokens.css type scale", () => {
	/* The six macOS text styles Trunk's sizes cluster on, size over line height.
	   docs/design-system.md names the role each one takes. */
	it("declares the six text steps with their line heights, and no other", () => {
		expect(tokens.entries("--text-")).toEqual([
			["--text-caption", "10px"],
			["--text-caption--line-height", "13px"],
			["--text-small", "11px"],
			["--text-small--line-height", "14px"],
			["--text-callout", "12px"],
			["--text-callout--line-height", "15px"],
			["--text-body", "13px"],
			["--text-body--line-height", "16px"],
			["--text-title", "15px"],
			["--text-title--line-height", "20px"],
			["--text-display", "22px"],
			["--text-display--line-height", "26px"],
		]);
	});

	it("declares the three weights", () => {
		expect(tokens.entries("--weight-")).toEqual([
			["--weight-regular", "400"],
			["--weight-medium", "500"],
			["--weight-semibold", "600"],
		]);
	});

	it.each(Object.entries(TEXT_STEPS))(
		"declares the %s step at the size text is measured at",
		(step, px) => {
			expect(tokens.valueOf(`--text-${step}`)).toBe(`${px}px`);
		},
	);

	it.each(Object.entries(TEXT_WEIGHTS))(
		"declares the %s weight at the one text is measured at",
		(name, weight) => {
			expect(tokens.valueOf(`--weight-${name}`)).toBe(`${weight}`);
		},
	);

	it("declares the unitless line heights for pills, headings and prose, and the ones a fixed-step paragraph and a code excerpt take on the grid", () => {
		expect(tokens.entries("--leading-")).toEqual([
			["--leading-none", "1"],
			["--leading-tight", "1.25"],
			["--leading-normal", "1.5"],
			["--leading-prose", "calc(5 * var(--u))"],
			["--leading-code", "calc(4 * var(--u))"],
		]);
	});

	it("declares tracking in em, so it follows the step it is set on", () => {
		expect(tokens.entries("--tracking-")).toEqual([
			["--tracking-wide", "0.02em"],
			["--tracking-wider", "0.04em"],
			["--tracking-widest", "0.08em"],
		]);
	});
});
