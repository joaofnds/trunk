import { pageText } from "./page-text.svelte.js";

export interface RowMetrics {
	readonly charWidthPx: number;
	readonly lineHeightPx: number;
	readonly monospace: boolean;
}

const PROBE_RUN = 100;
const SAME_WIDTH = 0.5;
const NORMAL_LINE_HEIGHT = 1.2;

/** In px because `getComputedStyle` resolves a multiple in a browser and returns
 *  it raw elsewhere, which silently turns 1.5 into 1.5px. A probe that measures a
 *  row carries it with the row's own `font-mono text-callout`, or it measures a
 *  different font. */
export const DIFF_LINE_HEIGHT = "18px";

/** `monospace` is false when the configured font advances "i" and "W"
 *  differently, where character-count arithmetic stops being exact. */
export function measureRowMetrics(probe: HTMLElement): RowMetrics {
	pageText();
	const style = getComputedStyle(probe);

	const narrow = runWidth(probe, "i");
	const wide = runWidth(probe, "W");
	const zero = runWidth(probe, "0");

	return {
		charWidthPx: zero / PROBE_RUN,
		lineHeightPx: resolveLineHeight(style),
		monospace: Math.abs(narrow - wide) < SAME_WIDTH,
	};
}

function runWidth(probe: HTMLElement, char: string): number {
	const span = document.createElement("span");
	span.style.position = "absolute";
	span.style.visibility = "hidden";
	span.style.whiteSpace = "pre";
	span.style.flex = "0 0 auto";
	span.textContent = char.repeat(PROBE_RUN);

	probe.appendChild(span);
	const width = span.getBoundingClientRect().width;
	probe.removeChild(span);

	return width;
}

function resolveLineHeight(style: CSSStyleDeclaration): number {
	const declared = Number.parseFloat(style.lineHeight);
	if (Number.isFinite(declared)) return declared;

	return Number.parseFloat(style.fontSize) * NORMAL_LINE_HEIGHT;
}

export function rowHeightFor(
	{
		contentChars,
		availableChars,
	}: { readonly contentChars: number; readonly availableChars: number },
	metrics: RowMetrics,
): number {
	if (availableChars <= 0) return metrics.lineHeightPx;

	const visualLines = Math.max(1, Math.ceil(contentChars / availableChars));

	return visualLines * metrics.lineHeightPx;
}

/** Zero means "not computable here". An unmeasured pane reporting a single
 *  column would make every row wrap to its character count. */
export function availableCharsFor(
	{
		paneWidthPx,
		gutterChars,
		paddingPx,
	}: {
		readonly paneWidthPx: number;
		readonly gutterChars: number;
		readonly paddingPx: number;
	},
	metrics: RowMetrics,
): number {
	if (metrics.charWidthPx <= 0 || paneWidthPx <= 0) return 0;

	const textWidth = paneWidthPx - paddingPx - gutterChars * metrics.charWidthPx;
	if (textWidth < metrics.charWidthPx) return 0;

	return Math.floor(textWidth / metrics.charWidthPx);
}
