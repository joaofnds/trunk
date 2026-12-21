import type { Page } from "playwright";

/** Opens the unstaged change to `file`, the way a reader does, from its row in
 *  the staging panel. */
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
