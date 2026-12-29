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

/** Where WebKit may break a line of a name. It lays the letters after one out on their
 *  own and kerns them to nothing before it, and a canvas kerns the whole text. */
const AFTER_A_BREAK = /(?<=[-…])/;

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
		let zoomed = 0;
		for (const part of text.split(AFTER_A_BREAK)) {
			zoomed += context.measureText(part).width;
		}
		const width = zoomed / this.zoom;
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

/** What a browser may add to texts by rounding each of their boxes up. */
const ROUNDING = 0.1;

/** The width a part of a label asks for, whatever it shows. A part that asked for the
 *  room its shortened text takes would never get the rest back. */
export function wholeWidth(room: number): string {
	return `${room + ROUNDING}px`;
}

export interface MiddleCut {
	readonly head: string;
	/** The letters left out, or nothing where the text fits whole and is all `head`. */
	readonly hidden: string;
	readonly tail: string;
}

/** Hides letters from the middle of a text until the rest fits beside an ellipsis,
 *  which stays however little room there is. `widthOf` is given the pieces that are left,
 *  since a browser kerns the letters where they meet only when one text holds them all. */
export function cutMiddle(
	text: string,
	maxWidth: number,
	widthOf: (...pieces: string[]) => number,
): MiddleCut {
	if (widthOf(text) <= maxWidth) return { head: text, hidden: "", tail: "" };

	const letters = Array.from(text);
	for (let kept = letters.length - 1; kept >= 1; kept--) {
		const headLength = Math.floor(kept / 2);
		const tailStart = letters.length - (kept - headLength);
		const head = letters.slice(0, headLength).join("");
		const tail = letters.slice(tailStart).join("");
		if (widthOf(head, "…", tail) > maxWidth) continue;

		const hidden = letters.slice(headLength, tailStart).join("");
		return { head, hidden, tail };
	}

	return { head: "", hidden: text, tail: "" };
}

export function truncateMiddle(
	text: string,
	maxWidth: number,
	font: TextFont,
	measureText: MeasureText,
): { text: string; width: number } {
	const widthOf = (...pieces: string[]) => measureText(pieces.join(""), font);
	const { head, hidden, tail } = cutMiddle(text, maxWidth, widthOf);
	const drawn = hidden === "" ? head : `${head}…${tail}`;
	const width = widthOf(drawn);

	return width <= maxWidth ? { text: drawn, width } : { text: "", width: 0 };
}
