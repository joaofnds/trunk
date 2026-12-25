import type { Page } from "playwright";

export async function openUnstagedFile(
	page: Page,
	file: string,
	signal: AbortSignal,
): Promise<void> {
	await page
		.getByTestId("staging-unstaged-section")
		.getByTitle(file, { exact: true })
		.click({ signal });
}
