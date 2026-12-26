import { contrastRatio, faded, over, type Rgb, srgbOf } from "./oklch.js";
import type { Palette } from "./palette.js";

/** Colors from the opaque one at the bottom to the one painted last. */
export type Stack = readonly [string, ...string[]];

interface Inked {
	readonly ink: string;
	readonly on: Stack;
	/** The token that dims the ink, or the `var()` that reads it. */
	readonly opacity?: string;
}

interface Apart {
	readonly fill: Stack;
	readonly beside: Stack;
	readonly target: number;
}

export interface Check {
	readonly label: string;
	readonly target: number;
	ratio(palette: Palette): number;
}

export interface Section {
	readonly title: string;
	readonly checks: readonly Check[];
}

interface Measured {
	readonly check: Check;
	readonly ratio: number;
	readonly met: boolean;
}

export interface Audit {
	readonly missed: number;
	report(shown: "all" | "missed"): string;
}

const AAA = 7;
const AA = 4.5;
const NON_TEXT = 3;

export function aaa(label: string, inked: Inked): Check {
	return { label, target: AAA, ratio: (palette) => inkRatio(inked, palette) };
}

export function aa(label: string, inked: Inked): Check {
	return { label, target: AA, ratio: (palette) => inkRatio(inked, palette) };
}

/** A mark that is not text, such as an icon, a dot or a focus ring. */
export function graphic(label: string, inked: Inked): Check {
	return {
		label,
		target: NON_TEXT,
		ratio: (palette) => inkRatio(inked, palette),
	};
}

export function apart(label: string, { fill, beside, target }: Apart): Check {
	return {
		label,
		target,
		ratio: (palette) =>
			contrastRatio(painted(fill, palette), painted(beside, palette)),
	};
}

export function audit(sections: readonly Section[], palette: Palette): Audit {
	const measured = sections.map(({ title, checks }) => ({
		title,
		pairs: checks.map((check): Measured => {
			const ratio = check.ratio(palette);
			return { check, ratio, met: ratio >= check.target };
		}),
	}));
	const missed = measured
		.flatMap((section) => section.pairs)
		.filter((pair) => !pair.met).length;

	return {
		missed,
		report(shown) {
			const blocks = measured
				.map(({ title, pairs }) => ({
					title,
					pairs: pairs.filter((pair) => shown === "all" || !pair.met),
				}))
				.filter((section) => section.pairs.length > 0)
				.map(({ title, pairs }) =>
					[`== ${title} ==`, ...pairs.map(lineOf), ""].join("\n"),
				);

			return [
				...blocks,
				missed === 0 ? "ALL TARGETS MET" : `${missed} TARGET(S) MISSED`,
			].join("\n");
		},
	};
}

function painted([base, ...layers]: Stack, palette: Palette): Rgb {
	return layers.reduce<Rgb>(
		(below, layer) => over(palette.color(layer), below),
		srgbOf(palette.color(base)),
	);
}

function inkRatio({ ink, on, opacity }: Inked, palette: Palette): number {
	const surface = painted(on, palette);
	const color = palette.color(ink);
	const drawn = opacity ? faded(color, palette.number(opacity)) : color;

	return contrastRatio(over(drawn, surface), surface);
}

function lineOf({ check, ratio, met }: Measured): string {
	const grade = check.target >= AA ? gradeOf(ratio) : "non-text";

	return `  ${met ? "OK" : "!!"}  ${ratio.toFixed(2)} ${grade} (>=${check.target}) ${check.label}`;
}

function gradeOf(ratio: number): string {
	if (ratio >= AAA) return "AAA ";

	if (ratio >= AA) return "AA  ";

	return "FAIL";
}
