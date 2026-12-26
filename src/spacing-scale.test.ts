import { describe, expect, it } from "vitest";
import {
	components,
	sourceOf,
	stylesheets,
} from "./__tests__/helpers/markup-guards/source-files.js";
import { FIXED_ROW_HEIGHT_VARS } from "./lib/diff/diff-row-heights.js";

const styled = [...components, ...stylesheets];

function offences(pattern: RegExp, allowed: (value: string) => boolean) {
	const found: string[] = [];
	for (const file of styled) {
		const source = sourceOf(file).replace(
			/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\//g,
			"",
		);
		for (const match of source.matchAll(pattern)) {
			const value = match[match.length - 1].trim();
			if (allowed(value)) continue;

			found.push(`${file}: ${match[0].trim()}`);
		}
	}
	return found;
}

const SMALLER_CONTROLS = new Set([
	"--control-xs-h",
	"--control-sm-h",
	"--control-lg-h",
]);

function barTokens(): string[] {
	const css = sourceOf("tokens.css");
	const chrome = Array.from(css.matchAll(/^\t(--[\w-]*h): /gm))
		.map(([, name]) => name)
		.filter((name) => !SMALLER_CONTROLS.has(name));
	const diffRows = Object.keys(FIXED_ROW_HEIGHT_VARS);
	return [...chrome, ...diffRows];
}

const namedPart = /^(0|auto|var\(--[\w-]+\)|[\d.]+em|@(?:px)?)$/;

const onScaleCalc =
	/calc\((?:\s|\d+|\*|\+|-|\/|\(|\)|var\(--(?:u|space-[0-6]|md-prose-inset)\))+\)/g;

const mask = (value: string) =>
	value.replace(/\{[^}]*\}/g, "@").replace(onScaleCalc, "@");

describe("spacing scale", () => {
	it("carries no raw pixel value in a gap, padding or margin", () => {
		const raw = offences(
			/(?<!scroll-)\b(?:gap|row-gap|column-gap|(?:padding|margin)(?:-(?:top|right|bottom|left))?): ([^;"\n]+)/g,
			(value) =>
				mask(value)
					.split(/\s+/)
					.every((part) => namedPart.test(part)),
		);

		expect(raw).toEqual([]);
	});

	it("offsets a scroll by named heights, never by a raw pixel", () => {
		const named =
			/^(0|var\(--[\w-]+\)|calc\((?:\s|\d+|\*|\+|-|\/|\(|\)|var\(--[\w-]+\))+\))$/;
		const raw = offences(
			/\bscroll-(?:padding|margin)(?:-(?:top|right|bottom|left|block|inline)(?:-(?:start|end))?)?: ([^;"\n]+)/g,
			(value) => named.test(value),
		);

		expect(raw).toEqual([]);
	});

	it("spells the hit target as its token, never as the literal", () => {
		const raw = offences(
			/\b(?:min-width|min-height): ([^;"\n]+)/g,
			(value) => mask(value).trim() !== "24px",
		);

		expect(raw).toEqual([]);
	});

	it("spends no layout on a bar's own rule", () => {
		const barHeight = new RegExp(
			`var\\((?:${barTokens().join("|")})\\)|\\{(?:BAR_HEIGHT|ROW_HEIGHT)\\}px`,
		);
		const raw: string[] = [];
		for (const file of styled) {
			const source = sourceOf(file).replace(
				/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\//g,
				"",
			);
			const blocks = [
				...source.matchAll(/\{\n((?:(?!\n[ \t]*\}).)*?)\n[ \t]*\}/gs),
				...source.matchAll(/style="((?:[^"]|\n)*?)"/g),
			];
			for (const [, body] of blocks) {
				if (
					barHeight.test(body) &&
					/border(?:-(?:bottom|top|left|right))?: [^;]*\d/.test(body)
				) {
					raw.push(file);
				}
			}
		}

		expect(Array.from(new Set(raw))).toEqual([]);
	});

	it("hides no declaration behind a comment the browser will not parse", () => {
		/* A CSS comment is not valid inside an HTML style attribute: the browser
		   drops the comment and every declaration after it, silently. A conflict
		   header lost its height, background and rule this way, while the source
		   still read correctly. */
		const raw: string[] = [];
		for (const file of styled) {
			const source = sourceOf(file);
			for (const [, body] of source.matchAll(/style="((?:[^"]|\n)*?)"/g)) {
				if (body.includes("/*")) raw.push(file);
			}
		}

		expect(Array.from(new Set(raw))).toEqual([]);
	});

	it("reaches for no Tailwind radius step beside the token", () => {
		const raw: string[] = [];
		for (const file of styled) {
			const source = sourceOf(file);
			for (const match of source.matchAll(
				/\brounded-(?:sm|md|lg|xl|2xl|3xl)\b/g,
			)) {
				raw.push(`${file}: ${match[0]}`);
			}
		}

		expect(raw).toEqual([]);
	});

	it("paints every corner with the one radius or a pill", () => {
		const raw = offences(
			/border-radius: ([^;"\n]+)/g,
			(value) =>
				value === "50%" ||
				value
					.split(/\s+/)
					.every(
						(part) => part === "0" || /^var\(--radius(-pill)?\)$/.test(part),
					),
		);

		expect(raw).toEqual([]);
	});

	it("only ever sets the prose inset to a spacing token or zero", () => {
		const raw = offences(
			/--md-prose-inset: ([^;"\n]+)/g,
			(value) => value === "0" || /^var\(--space-[0-6]\)$/.test(value),
		);

		expect(raw).toEqual([]);
	});
});
