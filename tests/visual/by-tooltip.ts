import type { Locator, Page } from "playwright";

export function byTooltip(within: Page | Locator, text: string): Locator {
	return within.locator(`[data-tooltip=${JSON.stringify(text)}]`);
}
