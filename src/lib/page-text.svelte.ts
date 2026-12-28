import { pageZoom } from "./page-zoom.svelte.js";
import { type PageFonts, pageFonts } from "./settings/page-fonts.svelte.js";

interface PageText {
	readonly fonts: PageFonts;
	readonly zoom: number;
}

const current = $derived<PageText>({ fonts: pageFonts(), zoom: pageZoom() });

/** What the width of a text follows: its font, and the zoom, since the system
 *  font spaces small letters wider apart. A measurement reads it, so that a
 *  reaction which measured runs again when either changes. */
export function pageText(): PageText {
	return current;
}
