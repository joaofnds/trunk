import type { Locator, Page } from "playwright";

export interface ProseSelection {
	readonly selected: string;
	readonly recolored: readonly string[];
	readonly filledWithSelection: boolean;
}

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

/** Holds the button down from the start of `from` to the end of `to`. */
export async function dragAcross(
	page: Page,
	ends: { readonly from: Locator; readonly to: Locator },
	signal: AbortSignal,
): Promise<void> {
	const from = await ends.from.boundingBox({ signal });
	const to = await ends.to.boundingBox({ signal });
	if (!from || !to) throw new Error("The text has no box to drag across.");

	await page.mouse.move(from.x + 1, from.y + from.height / 2);
	await page.mouse.down();
	await page.mouse.move(to.x + to.width - 1, to.y + to.height / 2, {
		steps: 8,
	});
	await page.mouse.up();
}

/** What the Select All menu item does. */
export function selectAll(page: Page): Promise<boolean> {
	return page.evaluate(() => document.execCommand("selectAll"));
}

export async function tripleClick(
	page: Page,
	text: Locator,
	signal: AbortSignal,
): Promise<string> {
	await text.click({ clickCount: 3, position: { x: 8, y: 4 }, signal });
	return selectedText(page);
}

export function selectedText(page: Page): Promise<string> {
	return page.evaluate(() => document.getSelection()?.toString() ?? "");
}
