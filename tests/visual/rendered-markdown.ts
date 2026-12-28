import type { Page } from "playwright";
import { openUnstagedFile } from "./unstaged-file.js";

export async function openRendered(
	page: Page,
	file: string,
	signal: AbortSignal,
): Promise<void> {
	await openUnstagedFile(page, file, signal);
	await page
		.getByRole("button", { name: "Show rendered markdown", exact: true })
		.click({ signal });
}

export async function showSideBySide(
	page: Page,
	signal: AbortSignal,
): Promise<void> {
	await page
		.getByRole("button", { name: "Side-by-side view", exact: true })
		.click({ signal });
}
