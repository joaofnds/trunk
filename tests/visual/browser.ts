import { existsSync } from "node:fs";
import { type Browser, type Page, webkit } from "playwright";
import { inject } from "vitest";
import type { Opened } from "./opened.js";

/** The window every capture is taken in, tall enough to hold the longest graph
 *  without scrolling. */
export const VIEWPORT = { width: 1200, height: 1800 };

/** WebKit, closed with the run, and the run's page server (global-setup.ts). */
export async function openBrowser(
	opened: Opened,
): Promise<{ browser: Browser; origin: string }> {
	const browser = await launchWebKit();
	opened.add(() => browser.close());

	return { browser, origin: inject("pageOrigin") };
}

export function newPage(browser: Browser): Promise<Page> {
	return browser.newPage({ viewport: VIEWPORT, deviceScaleFactor: 1 });
}

/** Playwright's own message for a missing browser installs every engine it
 *  ships. The suite needs WebKit alone, at the version this checkout pins. */
async function launchWebKit(): Promise<Browser> {
	if (!existsSync(webkit.executablePath())) {
		throw new Error(
			"Playwright's WebKit is not installed. Install it once with: mise exec -- bunx playwright install webkit",
		);
	}
	return webkit.launch();
}
