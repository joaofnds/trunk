import { COMPOSER_ROW } from "../composer-parts.js";
import { DIFF_LINE } from "../diff-parts.js";

export function composerAndLines(): string[] {
	return Array.from(
		document.querySelectorAll(`${COMPOSER_ROW}, ${DIFF_LINE}`),
	).map((el) => (el.matches(DIFF_LINE) ? "line" : "composer"));
}
