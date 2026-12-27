import { lineAt, withoutComments } from "../../../../scripts/source-text.js";

const BANNER_COLOR = /banner-(?:warning|info)-(?:bg|border)/g;

export function handDrawnBanners(source: string): string[] {
	const blanked = withoutComments(source);

	return Array.from(blanked.matchAll(BANNER_COLOR)).map((match) => {
		const line = lineAt(blanked, match.index);
		return `${match[0]} at line ${line}`;
	});
}
