import { lineAt, withoutComments } from "./source-text.js";

/** The shadows that raise a surface over the app: the utilities and the
 *  tokens behind them. */
const RAISED_SHADOW =
	/(?<![\w-])shadow-(?:md|lg)(?![\w-])|var\(--shadow-(?:md|lg|1|2)\)/g;

/** Every raised shadow a component draws itself, each with its line. A menu
 *  or a panel that opens over the app takes its surface from `Popover`, so
 *  every one floats at the same height with the same frame. */
export function raisedShadows(source: string): string[] {
	const blanked = withoutComments(source);

	return Array.from(blanked.matchAll(RAISED_SHADOW)).map((match) => {
		const line = lineAt(blanked, match.index);
		return `${match[0]} at line ${line}`;
	});
}
