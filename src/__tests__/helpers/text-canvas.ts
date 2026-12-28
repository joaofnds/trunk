const WIDE_GLYPH = /[0-9mwMW]/;

export const INSTALLED_FAMILY = "Installed Wide";

/** Per-glyph rather than uniform, so two equal-length strings can measure
 *  differently, as they do in a proportional font. */
export function stubTextWidth(text: string): number {
	return Array.from(text).reduce(
		(width, glyph) => width + (WIDE_GLYPH.test(glyph) ? 10 : 6),
		0,
	);
}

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

/** Measures an installed family only on a canvas in the document, as WebKit
 *  does. Anywhere else the family is unknown and its fallback answers. A letter
 *  is as wide at every size, the extreme of a font that spaces small ones wider. */
class StubTextContext {
	font = "";

	constructor(private readonly canvas: HTMLCanvasElement) {}

	measureText(text: string): { width: number } {
		const installed =
			this.canvas.isConnected && this.font.includes(INSTALLED_FAMILY);

		return { width: stubTextWidth(text) * (installed ? 2 : 1) };
	}
}

export function installTextCanvas(): void {
	HTMLCanvasElement.prototype.getContext = function getContext(
		this: HTMLCanvasElement,
	) {
		return new StubTextContext(this);
	} as unknown as typeof HTMLCanvasElement.prototype.getContext;
}
