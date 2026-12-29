const WIDE_GLYPH = /[0-9mwMW]/;

export const INSTALLED_FAMILY = "Installed Wide";

/** Every capital in it is as wide as an M, so `HEAD` is wider than `main`, as it
 *  is in most fonts. */
export const CAPITALS_FAMILY = "Installed Capitals";

/** Per-glyph rather than uniform, so two equal-length strings can measure
 *  differently, as they do in a proportional font. */
export function stubTextWidth(text: string): number {
	return Array.from(text).reduce(
		(width, glyph) => width + (WIDE_GLYPH.test(glyph) ? 10 : 6),
		0,
	);
}

const INSTALLED_FAMILIES = [
	{
		family: INSTALLED_FAMILY,
		widthOf: (text: string) => 2 * stubTextWidth(text),
	},
	{
		family: CAPITALS_FAMILY,
		widthOf: (text: string) => stubTextWidth(text.replaceAll(/[A-Z]/g, "M")),
	},
];

/** A width a test can work out by counting characters. */
export function sevenPerCharacter(text: string): number {
	return text.length * 7;
}

export function drawnAsOne(...pieces: string[]): number {
	return sevenPerCharacter(pieces.join(""));
}

/** A pixel wider at each seam, where a browser kerns no letters. */
export function drawnApart(...pieces: string[]): number {
	return drawnAsOne(...pieces) + pieces.length - 1;
}

const KERNED = /[-…](?=.)/g;

/** Measures an installed family only on a canvas in the document, as WebKit
 *  does. Anywhere else the family is unknown and its fallback answers. A letter
 *  is as wide at every size, the extreme of a font that spaces small ones wider,
 *  and stands a pixel closer to a hyphen or an ellipsis before it. */
class StubTextContext {
	font = "";

	constructor(private readonly canvas: HTMLCanvasElement) {}

	measureText(text: string): { width: number } {
		const installed = INSTALLED_FAMILIES.find(
			({ family }) => this.canvas.isConnected && this.font.includes(family),
		);

		const kerning = text.match(KERNED)?.length ?? 0;

		return { width: (installed?.widthOf ?? stubTextWidth)(text) - kerning };
	}
}

export function installTextCanvas(): void {
	HTMLCanvasElement.prototype.getContext = function getContext(
		this: HTMLCanvasElement,
	) {
		return new StubTextContext(this);
	} as unknown as typeof HTMLCanvasElement.prototype.getContext;
}
