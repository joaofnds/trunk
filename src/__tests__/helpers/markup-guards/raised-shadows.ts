import { lineAt, withoutComments } from "../../../../scripts/source-text.js";

const RAISED_SHADOW =
	/(?<![\w-])shadow-(?:md|lg)(?![\w-])|var\(--shadow-(?:md|lg|1|2)\)/g;

export function raisedShadows(source: string): string[] {
	const blanked = withoutComments(source);

	return Array.from(blanked.matchAll(RAISED_SHADOW)).map((match) => {
		const line = lineAt(blanked, match.index);
		return `${match[0]} at line ${line}`;
	});
}
