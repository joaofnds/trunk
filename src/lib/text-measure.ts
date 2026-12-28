import { pageText } from "./page-text.svelte.js";
import {
	TEXT_STEPS,
	TEXT_WEIGHTS,
	type TextStep,
	type TextWeight,
} from "./type-scale.js";

export interface TextFont {
	readonly family: "sans" | "mono";
	readonly weight: TextWeight;
	readonly step: TextStep;
	/** WebKit lays out HTML inside an SVG as if the page were not zoomed. */
	readonly insideSvg?: true;
}

export type MeasureText = (text: string, font: TextFont) => number;

class FontWidths {
	readonly #widths = new Map<string, number>();

	constructor(
		private readonly canvasFont: string,
		private readonly zoom: number,
	) {}

	of(text: string): number {
		const known = this.#widths.get(text);
		if (known !== undefined) return known;

		context ??= createContext();
		context.font = this.canvasFont;
		const width = context.measureText(text).width / this.zoom;
		this.#widths.set(text, width);

		return width;
	}
}

let context: CanvasRenderingContext2D | undefined;
const widthsByFont = new Map<TextFont, FontWidths>();
let measuredText = pageText();

export function measureTextWidth(text: string, font: TextFont): number {
	return widthsIn(font).of(text);
}

function widthsIn(font: TextFont): FontWidths {
	const page = pageText();
	if (page !== measuredText) {
		widthsByFont.clear();
		measuredText = page;
	}

	const known = widthsByFont.get(font);
	if (known) return known;

	const family = getComputedStyle(document.documentElement).getPropertyValue(
		`--font-${font.family}`,
	);
	const weight = TEXT_WEIGHTS[font.weight];
	const zoom = font.insideSvg ? 1 : page.zoom;
	const px = TEXT_STEPS[font.step] * zoom;
	const started = new FontWidths(`${weight} ${px}px ${family}`, zoom);
	widthsByFont.set(font, started);

	return started;
}

/** WebKit finds a font the user installed only for a canvas in the document. An
 *  `OffscreenCanvas`, or one left out of it, measures the fallback instead. */
function createContext(): CanvasRenderingContext2D {
	const canvas = document.createElement("canvas");
	canvas.hidden = true;
	document.body.append(canvas);

	const created = canvas.getContext("2d");
	if (!created) throw new Error("Could not get a 2d context to measure text");

	return created;
}

export function truncateMiddle(
	text: string,
	maxWidth: number,
	font: TextFont,
	measureText: MeasureText,
): { text: string; width: number } {
	if (text === "") return { text: "", width: 0 };

	const measure = (t: string) => measureText(t, font);
	const fullWidth = measure(text);
	if (fullWidth <= maxWidth) return { text, width: fullWidth };

	const ellipsis = "…";
	const chars = Array.from(text);

	for (let kept = chars.length - 1; kept >= 1; kept--) {
		const headLength = Math.floor(kept / 2);
		const head = chars.slice(0, headLength).join("");
		const tail = chars.slice(chars.length - (kept - headLength)).join("");
		const candidate = head + ellipsis + tail;
		const w = measure(candidate);
		if (w <= maxWidth) return { text: candidate, width: w };
	}

	const ellipsisWidth = measure(ellipsis);
	if (ellipsisWidth > maxWidth) return { text: "", width: 0 };

	return { text: ellipsis, width: ellipsisWidth };
}
