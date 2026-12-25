import type { Page } from "playwright";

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
