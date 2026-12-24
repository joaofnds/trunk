/** The families the user chose, by name. One left out draws its default. */
export interface PageFonts {
	readonly interface?: string | undefined;
	readonly text?: string | undefined;
	readonly monospace?: string | undefined;
}

export type FontRole = keyof PageFonts;

/** The token each font is drawn through, and what stands behind a family that is
 *  not installed. Text falls back to the interface's font, chosen or not. */
const TOKENS = {
	interface: { token: "--font-sans", fallback: "var(--default-sans)" },
	text: { token: "--font-prose", fallback: "var(--font-sans)" },
	monospace: { token: "--font-mono", fallback: "var(--default-mono)" },
} as const;

let current = $state.raw<PageFonts>({});

/** The fonts the page draws in. A measurement of text reads them, so that a
 *  reaction which measured runs again when one changes. */
export function pageFonts(): PageFonts {
	return current;
}

export function setPageFonts(fonts: PageFonts): void {
	const style = document.documentElement.style;
	for (const role of ["interface", "text", "monospace"] as const) {
		const token = TOKENS[role].token;
		const family = fonts[role];

		if (family === undefined) style.removeProperty(token);
		else style.setProperty(token, fontStack(role, family));
	}

	current = fonts;
}

/** The CSS families that draw `role` in `family`, or in its default when it is
 *  undefined. */
export function fontStack(role: FontRole, family: string | undefined): string {
	const fallback = TOKENS[role].fallback;

	return family === undefined ? fallback : `${quoted(family)}, ${fallback}`;
}

function quoted(family: string): string {
	return `"${family.replaceAll(/["\\]/g, "\\$&")}"`;
}
