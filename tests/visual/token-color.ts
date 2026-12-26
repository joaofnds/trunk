import type { Page } from "playwright";

export function tokenColor(page: Page, token: string): Promise<string> {
	return page.evaluate((token) => {
		const swatch = document.createElement("span");
		swatch.style.color = `var(${token})`;
		document.body.append(swatch);
		const { color } = getComputedStyle(swatch);
		swatch.remove();

		return color;
	}, token);
}
