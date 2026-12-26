import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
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

const tokens = readFileSync(
	resolve(process.cwd(), "src/tokens.css"),
	"utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

function isLength(value: string): boolean {
	return /^(?:0|-?[\d.]+px|calc\([^,]*\))$/.test(value.trim());
}

describe("tokens.css lengths", () => {
	const unit = tokens.match(/^\t--u: (\d+)px;$/m)?.[1];
	const lengths = Array.from(
		tokens.matchAll(/^\t(--[\w-]+): calc\((\d+) \* var\(--u\)\);$/gm),
	);

	function multiple(name: string) {
		return Number(lengths.find(([, token]) => token === name)?.[2]);
	}

	it("states the unit the constants are built from", () => {
		expect(unit).toBe(String(UNIT));
	});

	/* Named one by one, because the rule is that a length is on the scale and
	   these are the exceptions. An allowlist of prefixes would let a token
	   reintroduced under a new name, such as a second bar height, pass unread. */
	const offScaleByDesign = new Set(["--u", "--radius-pill"]);

	/** Every `--token: value;` in `:root`, including the ones biome wraps across
	 *  lines. Matching only single-line declarations left `--field-mark-gutter` and
	 *  `--dialog-drop` outside every guard here, so whether a token was checked came
	 *  down to whether its line was long enough for the formatter to break it.
	 *  Whitespace inside the value is collapsed so a wrapped calc() compares the
	 *  same as an unwrapped one. */
	function declarations(): [string, string, string][] {
		return Array.from(tokens.matchAll(/^\t(--[\w-]+):\s([^;]+);/gm)).map(
			([line, name, value]) => [
				line,
				name,
				value
					.replace(/\s+/g, " ")
					.replace(/\(\s+/g, "(")
					.replace(/\s+\)/g, ")")
					.trim(),
			],
		);
	}

	it("expresses every declared length as a whole number of units", () => {
		const declared = declarations().filter(
			([, name, value]) =>
				!offScaleByDesign.has(name) &&
				!typeScaleTokens.has(name) &&
				isLength(value),
		);
		const onScale = /^calc\(\d+ \* var\(--u\)(?: \+ 1px)?\)$/;
		const offScale = declared.filter(
			([, , value]) => value !== "0" && !onScale.test(value),
		);

		expect(offScale.map(([line]) => line.trim())).toEqual([]);
	});

	it("declares no length token nothing reads", () => {
		const read = sources.map(sourceOf);
		const unread = declarations()
			.filter(([, , value]) => isLength(value))
			.map(([, name]) => name)
			.filter((name) => !offScaleByDesign.has(name))
			.filter((name) => !typeScaleTokens.has(name))
			.filter((name) => !read.some((text) => text.includes(`var(${name})`)));

		expect(unread).toEqual([]);
	});

	it.each([
		{ token: "--bar-h", constant: BAR_HEIGHT },
		{ token: "--row-h", constant: ROW_HEIGHT },
		{ token: "--control-sm-h", constant: CONTROL_SM_HEIGHT },
	])("gives $token the height its constant assumes", ({ token, constant }) => {
		expect(multiple(token) * UNIT).toBe(constant);
	});

	it("gives the minimum hit target the 24px WCAG 2.2 asks for", () => {
		expect(multiple("--target-min") * UNIT).toBe(24);
	});

	it("uses the pane bar height for the diff's hunk headers", () => {
		expect(FIXED_ROW_HEIGHTS.hunkHeader).toBe(BAR_HEIGHT);
	});
});

it("runs a scripted animation as long as a stylesheet's fast one", () => {
	expect(tokens).toContain(`--duration-fast: ${FAST_MS}ms;`);
});

/* The six macOS text styles Trunk's sizes cluster on, size over line height
   in px. docs/design-system.md names the role each one takes. */
const TYPE_SCALE: Record<string, [number, number]> = {
	caption: [10, 13],
	small: [11, 14],
	callout: [12, 15],
	body: [13, 16],
	title: [15, 20],
	display: [22, 26],
};
const typeScaleTokens = new Set(
	Object.keys(TYPE_SCALE).flatMap((step) => [
		`--text-${step}`,
		`--text-${step}--line-height`,
	]),
);

describe("tokens.css type scale", () => {
	function declared(name: string): string | undefined {
		return tokens.match(new RegExp(`^\t${name}: ([^;]+);$`, "m"))?.[1];
	}

	it.each(Object.entries(TYPE_SCALE))(
		"pairs the %s step with its line height",
		(step, [size, lineHeight]) => {
			expect(declared(`--text-${step}`)).toBe(`${size}px`);
			expect(declared(`--text-${step}--line-height`)).toBe(`${lineHeight}px`);
		},
	);

	it("declares no text step outside the scale", () => {
		const steps = Array.from(tokens.matchAll(/^\t(--text-[\w-]+):/gm)).map(
			([, n]) => n,
		);

		expect(steps.filter((name) => !typeScaleTokens.has(name))).toEqual([]);
	});

	it("declares the three weights", () => {
		expect(declared("--weight-regular")).toBe("400");
		expect(declared("--weight-medium")).toBe("500");
		expect(declared("--weight-semibold")).toBe("600");
	});

	it("declares the unitless line heights for pills, headings and prose", () => {
		expect(declared("--leading-none")).toBe("1");
		expect(declared("--leading-tight")).toBe("1.25");
		expect(declared("--leading-normal")).toBe("1.5");
	});

	it("declares the line heights a fixed-step paragraph and a code excerpt take on the grid", () => {
		expect(declared("--leading-prose")).toBe("calc(5 * var(--u))");
		expect(declared("--leading-code")).toBe("calc(4 * var(--u))");
	});

	it("declares tracking in em, so it follows the step it is set on", () => {
		expect(declared("--tracking-wide")).toBe("0.02em");
		expect(declared("--tracking-wider")).toBe("0.04em");
		expect(declared("--tracking-widest")).toBe("0.08em");
	});
});
