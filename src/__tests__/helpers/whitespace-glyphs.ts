/** The glyphs drawn over the whitespace they stand for, in reading order. */
export function glyphsOver(container: Element): string {
	return Array.from(
		container.querySelectorAll("[data-glyph]"),
		(blank) => blank.getAttribute("data-glyph") ?? "",
	).join("");
}
