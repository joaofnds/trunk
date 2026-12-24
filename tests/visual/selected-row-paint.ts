import type { Locator } from "playwright";

/** What a selected row draws. */
export interface RowPaint {
	/** Whether its fill is `accent` percent of the accent colour. */
	readonly tint: boolean;
	readonly outline: string;
	readonly shadow: string;
	readonly border: string;
	readonly clip: string;
	readonly fillsPane: boolean;
}

/** The look every selected row shares. */
export const FILLED_EDGE_TO_EDGE: RowPaint = {
	tint: true,
	outline: "none",
	shadow: "none",
	border: "0px",
	clip: "border-box",
	fillsPane: true,
};

export function rowPaint(
	row: Locator,
	accent: number,
	signal: AbortSignal,
): Promise<RowPaint> {
	return row.evaluate(paintOf, accent, { signal });
}

/** Runs in the page. */
function paintOf(row: Element, accent: number): RowPaint {
	const swatch = row.appendChild(document.createElement("span"));
	swatch.style.color = `color-mix(in oklch, var(--color-accent) ${accent}%, transparent)`;
	const tint = getComputedStyle(swatch).color;
	swatch.remove();

	const style = getComputedStyle(row);
	const pane = row.closest('[role="listbox"], [role="tree"]');
	const bounds = row.getBoundingClientRect();
	const paneBounds = pane?.getBoundingClientRect();
	return {
		tint: style.backgroundColor === tint,
		outline: style.outlineStyle,
		shadow: style.boxShadow,
		border: style.borderWidth,
		clip: style.backgroundClip,
		fillsPane:
			paneBounds !== undefined &&
			bounds.width > 0 &&
			bounds.left <= paneBounds.left &&
			bounds.right >= paneBounds.right,
	};
}
