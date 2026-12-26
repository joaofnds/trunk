import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { tick, untrack } from "svelte";
import { onTestFinished } from "vitest";
import {
	type PageFonts,
	pageFonts,
	setPageFonts,
} from "../../lib/settings/page-fonts.svelte.js";

const TOKENS = readFileSync(resolve(process.cwd(), "src/tokens.css"), "utf8");

/** Draws the page in `fonts` until the test finishes. jsdom loads no
 *  stylesheet, so the tokens that name the default fonts come with it. */
export async function drawPageIn(fonts: PageFonts): Promise<void> {
	const tokens = document.createElement("style");
	tokens.textContent = TOKENS;
	document.head.append(tokens);
	onTestFinished(() => {
		setPageFonts({});
		tokens.remove();
	});

	setPageFonts(fonts);
	await tick();
}

/** Whether a test chose `font`, for a stubbed layout that widens with it. Read
 *  untracked, since a layout tells nothing in the page that it has changed. */
export function isChosen(font: keyof PageFonts): boolean {
	return untrack(pageFonts)[font] !== undefined;
}

export function pageFamilies() {
	const page = getComputedStyle(document.documentElement);
	const listed = (name: string) =>
		page.getPropertyValue(name).replaceAll(/\s+/g, " ");

	return {
		interface: listed("--font-sans"),
		text: listed("--font-prose"),
		monospace: listed("--font-mono"),
	};
}
