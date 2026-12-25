import type { Markup } from "../../lib/markup.js";

export function aMarkup(html: string): Markup {
	return { markup: html } as Markup;
}
