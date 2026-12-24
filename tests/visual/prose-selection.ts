import type { Locator, Page } from "playwright";

/** What a drag across a run of prose selected and how the page paints it. */
export interface ProseSelection {
	readonly selected: string;
	/** Each element in the run whose selected text keeps a color other than
	 *  its own, by its text. */
	readonly recolored: readonly string[];
	/** Whether every element in the run fills its selection with the app's
	 *  selection color. */
	readonly filledWithSelection: boolean;
}

/** Drags across `text` from its first glyph to its last, the way a reader
 *  selects a sentence, and reads the selection it leaves. */
export async function selectProse(
	page: Page,
	text: Locator,
	signal: AbortSignal,
): Promise<ProseSelection> {
	await text.scrollIntoViewIfNeeded({ signal });
	const box = await text.boundingBox({ signal });
	if (!box) throw new Error("The text has no box to drag across.");

	const y = box.y + box.height / 2;
	await page.mouse.move(box.x + 1, y);
	await page.mouse.down();
	await page.mouse.move(box.x + box.width - 1, y, { steps: 8 });
	await page.mouse.up();

	return text.evaluate((element) => {
		const swatch = document.createElement("span");
		swatch.style.backgroundColor = "var(--color-selection)";
		document.body.append(swatch);
		const fill = getComputedStyle(swatch).backgroundColor;
		swatch.remove();

		const pieces = [element, ...element.querySelectorAll("*")];
		return {
			selected: document.getSelection()?.toString() ?? "",
			recolored: pieces
				.filter(
					(piece) =>
						getComputedStyle(piece, "::selection").color !==
						getComputedStyle(piece).color,
				)
				.map((piece) => piece.textContent ?? ""),
			filledWithSelection: pieces.every(
				(piece) =>
					getComputedStyle(piece, "::selection").backgroundColor === fill,
			),
		};
	});
}
