import type { Markup } from "../../lib/markup.js";

/** `html` as the backend hands it to the window, for a test that stands in for
 *  the backend: the one place a test makes a Markup. */
export function aMarkup(html: string): Markup {
	return { markup: html } as Markup;
}
