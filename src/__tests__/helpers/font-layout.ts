import { untrack } from "svelte";
import { pageZoom } from "../../lib/page-zoom.svelte.js";
import {
	type PageFonts,
	pageFonts,
} from "../../lib/settings/page-fonts.svelte.js";
import type { LayoutBox } from "./layout-stub.js";

type Measure = (element: Element) => Partial<LayoutBox> | undefined;

/** Draws a run of the letter W `width` wide and every other run in the page's own
 *  box, as a font that is not fixed-pitch does. */
export function wideLetterW(width: number): Measure {
	return (element) =>
		element.textContent?.startsWith("WW") ? { width } : undefined;
}

export function wideSpans(width: number): Measure {
	return (element) => (element.tagName === "SPAN" ? { width } : undefined);
}

/** The choice is read untracked, since a layout tells nothing in the page that
 *  it has changed. */
export function onceChosen(font: keyof PageFonts, drawn: Measure): Measure {
	return (element) =>
		untrack(pageFonts)[font] === undefined ? undefined : drawn(element);
}

export function onceZoomed(drawn: Measure): Measure {
	return (element) => (untrack(pageZoom) === 1 ? undefined : drawn(element));
}
