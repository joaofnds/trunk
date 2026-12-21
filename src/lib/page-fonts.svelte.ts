/** The families the user chose, by name. One left out draws its default. */
export interface PageFonts {
	readonly interface?: string;
	readonly text?: string;
	readonly monospace?: string;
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
	const { style } = document.documentElement;
	for (const font of ["interface", "text", "monospace"] as const) {
		const { token, fallback } = TOKENS[font];
		const family = fonts[font];

		if (family === undefined) style.removeProperty(token);
		else style.setProperty(token, `${quoted(family)}, ${fallback}`);
	}

	current = fonts;
}

function quoted(family: string): string {
	return `"${family.replaceAll(/["\\]/g, "\\$&")}"`;
}
