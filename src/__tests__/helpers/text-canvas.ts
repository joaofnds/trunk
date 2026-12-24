const WIDE_GLYPH = /[0-9mwMW]/;

/** Stands for a font the user installed, whose every glyph is twice as wide. */
export const INSTALLED_FAMILY = "Installed Wide";

/** Per-glyph rather than uniform, so two equal-length strings can measure
 *  differently, as they do in a proportional font. */
export function stubTextWidth(text: string): number {
	return Array.from(text).reduce(
		(width, glyph) => width + (WIDE_GLYPH.test(glyph) ? 10 : 6),
		0,
	);
}

/** Measures an installed family only on a canvas in the document, as WebKit
 *  does. Anywhere else the family is unknown and its fallback answers. */
class StubTextContext {
	font = "";

	constructor(private readonly canvas: HTMLCanvasElement) {}

	measureText(text: string): { width: number } {
		const installed =
			this.canvas.isConnected && this.font.includes(INSTALLED_FAMILY);

		return { width: stubTextWidth(text) * (installed ? 2 : 1) };
	}
}

/** jsdom has no canvas context, so every mount that measures text needs one. */
export function installTextCanvas(): void {
	HTMLCanvasElement.prototype.getContext = function getContext(
		this: HTMLCanvasElement,
	) {
		return new StubTextContext(this);
	} as unknown as typeof HTMLCanvasElement.prototype.getContext;
}
