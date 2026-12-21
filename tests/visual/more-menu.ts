import type { Page } from "playwright";

/** Chooses `item` from the More menu of the diff toolbar, as a reader does:
 *  opens the menu from its button, then picks the item by its label. */
export async function chooseFromMore(
	page: Page,
	item: string,
	signal: AbortSignal,
): Promise<void> {
	await page
		.getByRole("button", { name: "More view options" })
		.click({ signal });
	await page.waitForFunction(
		() => window.__trunkMenu.items().length > 0,
		null,
		{ signal },
	);
	await page.evaluate((label) => window.__trunkMenu.choose(label), item);
}
