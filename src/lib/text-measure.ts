import { pageFonts } from "./settings/page-fonts.svelte.js";

/** What text is drawn in: one of the page's families, at a weight and a size. */
export interface TextFont {
	readonly family: "sans" | "mono";
	readonly weight: 400 | 500 | 600 | 700;
	readonly sizePx: number;
}

export type MeasureText = (text: string, font: TextFont) => number;

interface FontMeasurements {
	readonly canvasFont: string;
	readonly widths: Map<string, number>;
}

let context: CanvasRenderingContext2D | undefined;
const measurements = new Map<TextFont, FontMeasurements>();
let measuredFonts = pageFonts();

/** The width the page draws the text at, kept until the page's fonts change. */
export function measureTextWidth(text: string, font: TextFont): number {
	const { canvasFont, widths } = measurementsIn(font);
	const measured = widths.get(text);
	if (measured !== undefined) return measured;

	context ??= createContext();
	context.font = canvasFont;
	const { width } = context.measureText(text);
	widths.set(text, width);

	return width;
}

function measurementsIn(font: TextFont): FontMeasurements {
	const fonts = pageFonts();
	if (fonts !== measuredFonts) {
		measurements.clear();
		measuredFonts = fonts;
	}

	const known = measurements.get(font);
	if (known) return known;

	const family = getComputedStyle(document.documentElement).getPropertyValue(
		`--font-${font.family}`,
	);
	const started = {
		canvasFont: `${font.weight} ${font.sizePx}px ${family}`,
		widths: new Map<string, number>(),
	};
	measurements.set(font, started);

	return started;
}

/** WebKit finds a font the user installed only for a canvas in the document. An
 *  `OffscreenCanvas`, or one left out of it, measures the fallback instead. */
function createContext(): CanvasRenderingContext2D {
	const canvas = document.createElement("canvas");
	canvas.hidden = true;
	document.body.append(canvas);

	const created = canvas.getContext("2d");
	if (!created) throw new Error("Failed to get a 2d context to measure text");

	return created;
}

/**
 * Truncates text with ellipsis ("…") to fit within maxWidth.
 * Returns the (possibly truncated) text and its measured width.
 *
 * - If text fits: returns { text, width }
 * - If text too long: keeps as much of its head and tail as fits around one "…"
 *   (U+2026) in the middle, the tail taking the odd character
 * - If only "…" fits: returns { text: "…", width: ellipsisWidth }
 * - If not even "…" fits: returns { text: "", width: 0 }
 * - If empty string: returns { text: "", width: 0 }
 */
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
