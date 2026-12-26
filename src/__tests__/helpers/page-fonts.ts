import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { tick } from "svelte";
import { onTestFinished } from "vitest";
import {
	type PageFonts,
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
