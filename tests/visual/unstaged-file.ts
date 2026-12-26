import type { Page } from "playwright";
import { byTooltip } from "./by-tooltip.js";

export async function openUnstagedFile(
	page: Page,
	file: string,
	signal: AbortSignal,
): Promise<void> {
	await byTooltip(page.getByTestId("staging-unstaged-section"), file).click({
		signal,
	});
}
