import { untrack } from "svelte";
import {
	type PageFonts,
	pageFonts,
} from "../../lib/settings/page-fonts.svelte.js";
import type { LayoutBox } from "./layout-stub.js";

type Measure = (el: Element) => Partial<LayoutBox> | undefined;

/** Draws a run of the letter W `width` wide and every other run in the page's own
 *  box, as a font that is not fixed-pitch does. */
export function wideLetterW(width: number): Measure {
	return (el) => (el.textContent?.startsWith("WW") ? { width } : undefined);
}

export function wideSpans(width: number): Measure {
	return (el) => (el.tagName === "SPAN" ? { width } : undefined);
}

/** Measures as `drawn` says from the moment a test chooses `font`. The choice is read
 *  untracked, since a layout tells nothing in the page that it has changed. */
export function onceChosen(font: keyof PageFonts, drawn: Measure): Measure {
	return (el) =>
		untrack(pageFonts)[font] === undefined ? undefined : drawn(el);
}
