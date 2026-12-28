import type { Locator, Page } from "playwright";

export async function chooseFromMore(
	page: Page,
	item: string,
	signal: AbortSignal,
): Promise<void> {
	await chooseFromMenu(
		page.getByRole("button", { name: "More view options" }),
		item,
		signal,
	);
}

export async function chooseFromMenu(
	opener: Locator,
	item: string,
	signal: AbortSignal,
): Promise<void> {
	await opener.click({ signal });
	await chooseItem(opener.page(), item, signal);
}

export async function chooseItem(
	page: Page,
	item: string,
	signal: AbortSignal,
): Promise<void> {
	await page.waitForFunction(
		() => window.__trunkMenu.items().length > 0,
		null,
		{ signal },
	);
	await page.evaluate((label) => window.__trunkMenu.choose(label), item);
}
