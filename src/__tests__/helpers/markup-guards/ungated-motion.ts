import { parse } from "svelte/compiler";
import {
	blanked,
	lineAt,
	withoutComments,
} from "../../../../scripts/source-text.js";

const STRING = /(["'`])((?:(?!\1)[^\\])*)\1/g;
const MOVES = /(?:^|[\s:])transition(?:-(?!none|\[)[a-z]+)?(?=\s|$)/;
const STILL = "motion-reduce:transition-none";

/** Each string is judged alone, so a variant that forgets the still form fails
 *  beside one that has it. */
export function ungatedTransitions(source: string): string[] {
	const drawn = withoutComments(withoutStyle(source));

	return Array.from(drawn.matchAll(STRING))
		.filter(([, , text]) => MOVES.test(text) && !text.includes(STILL))
		.map((found) => `${found[2]} at line ${lineAt(drawn, found.index)}`);
}

function withoutStyle(source: string): string {
	const style = parse(source, { modern: true }).css;
	if (!style) return source;

	return (
		source.slice(0, style.start) +
		blanked(source.slice(style.start, style.end)) +
		source.slice(style.end)
	);
}

const EASES = /(?<![\w-])(?:transition|animation)\s*:(?!\s*none)/;
const REDUCED = /@media\s*\(prefers-reduced-motion:\s*reduce\)/;

export function movesWithoutReducedForm(css: string): boolean {
	return EASES.test(css) && !REDUCED.test(css);
}
