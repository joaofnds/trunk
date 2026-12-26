import { lineAt, withoutComments } from "./source-text.js";

const STYLE = /<style[\s\S]*?<\/style>/g;
const STRING = /(["'`])((?:(?!\1)[^\\])*)\1/g;
const MOVES = /(?:^|[\s:])transition(?:-(?!none|\[)[a-z]+)?(?=\s|$)/;
const STILL = "motion-reduce:transition-none";

/** The class strings that ease a change and keep easing it for a user who asked
 *  for less motion. Each string is judged alone, so a variant that forgets the
 *  still form fails beside one that has it. */
export function ungatedTransitions(source: string): string[] {
	const drawn = withoutComments(source).replace(STYLE, (style) =>
		style.replace(/[^\n]/g, " "),
	);

	return Array.from(drawn.matchAll(STRING))
		.filter(([, , text]) => MOVES.test(text) && !text.includes(STILL))
		.map((found) => `${found[2]} at line ${lineAt(drawn, found.index)}`);
}

const EASES = /(?<![\w-])(?:transition|animation)\s*:(?!\s*none)/;
const REDUCED = /@media\s*\(prefers-reduced-motion:\s*reduce\)/;

/** Whether a stylesheet moves something and never says how it holds still. */
export function movesWithoutReducedForm(css: string): boolean {
	const rules = withoutComments(css);
	return EASES.test(rules) && !REDUCED.test(rules);
}

export function componentStyle(source: string): string {
	return Array.from(source.matchAll(STYLE), ([style]) => style).join("\n");
}
