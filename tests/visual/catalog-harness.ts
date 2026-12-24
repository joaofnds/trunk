import type { Browser, JSHandle, Locator, Page } from "playwright";
import { mismatch } from "./baseline.js";
import { newPage, openBrowser } from "./browser.js";
import { type CaptureTest, NEVER_ABANDONED } from "./capture-test.js";
import { closeAfterFailure, Opened } from "./opened.js";
import "./page/bindings.js";
import type { FocusWalk } from "./page/focus-walk.js";
import { pixelDifference } from "./pixel-difference.js";
import { CATALOG_PAGE } from "./server.js";
import { painted, settled } from "./settle.js";

/** The catalog's text: each label marked `data-catalog-text`, and under
 *  `data-catalog-labels` the ones a primitive draws from its props. An empty
 *  span there, a switch's thumb or a status dot, is paint and stays drawn. */
const MASKED_TEXT =
	"[data-catalog-text], [data-catalog-labels] :is(h3, h4, summary, span:not(:has(*)):not(:empty))";

/** Stops the focus test walks before it calls Tab's cycle endless, well past
 *  the controls the catalog draws. */
const MAX_TAB_STOPS = 1000;

/** Tab presses between two asks whether the walk came back round. Each ask is
 *  a round trip to the page, which a loaded runner makes slow. */
const TAB_STOPS_PER_CHECK = 25;

/**
 * The design catalog (`src/lib/ui/Catalog.svelte`), served by Vite to one
 * WebKit page with no host behind it: the catalog mounts tokens and primitives
 * alone and asks the backend nothing.
 */
export class CatalogHarness {
	private constructor(
		private readonly browser: Browser,
		private readonly page: Page,
		private readonly url: string,
		private readonly opened: Opened,
	) {}

	static async setup(): Promise<CatalogHarness> {
		const opened = new Opened();
		try {
			const { browser, origin } = await openBrowser(opened);
			const page = await newPage(browser);
			opened.add(() => page.close());

			const url = new URL(CATALOG_PAGE, origin).href;
			return new CatalogHarness(browser, page, url, opened);
		} catch (error) {
			return closeAfterFailure(opened, error);
		}
	}

	/** The page takes its first capture here, and the test takes only a later
	 *  one, which costs less, as each graph page's does. A capture that fails
	 *  here is taken again by the test, which reports the failure. */
	async warmUp(): Promise<void> {
		await this.captureUntil(NEVER_ABANDONED).catch(() => undefined);
	}

	/** The whole catalog with every text label masked, since glyphs differ
	 *  between machines by more than the tolerance (docs/visual-regression.md)
	 *  and the tokens and primitives around them are what the baseline pins. */
	capture(test: CaptureTest): Promise<Buffer> {
		return this.captureUntil(test.signal);
	}

	/** Each piece of text the catalog draws where no mask covers it. */
	async unmaskedText(test: CaptureTest): Promise<string[]> {
		const catalog = await this.loaded(test.signal);

		return catalog.evaluate(textOutside, MASKED_TEXT);
	}

	/** Each place the catalog's focus draws something other than the app's
	 *  marks: the browser's own ring wherever the page puts the focus on load,
	 *  and at every stop the keyboard reaches, a mark that is missing or not the
	 *  accent, or on a field the user types into, any accent ring or a frame
	 *  that stays as it rests. Option-Tab walks the stops, since WebKit's plain
	 *  Tab skips buttons unless the system's keyboard navigation is on. */
	async misdrawnFocus(test: CaptureTest): Promise<string[]> {
		const catalog = await this.loaded(test.signal);
		const rings = await catalog.evaluate((catalog) =>
			window.__trunkFocus.browserRings(catalog),
		);
		const walk = await catalog.evaluateHandle((catalog) =>
			window.__trunkFocus.watch(catalog),
		);
		const cameRound = await this.tabsBackRound(walk);
		if (!cameRound) {
			return [...rings, `Tab never came back round in ${MAX_TAB_STOPS} stops`];
		}

		return [
			...rings,
			...(await walk.evaluate((walk) => [
				...walk.misdrawn,
				...walk.unreached(),
			])),
		];
	}

	private async tabsBackRound(walk: JSHandle<FocusWalk>): Promise<boolean> {
		for (let stop = 0; stop < MAX_TAB_STOPS; stop += TAB_STOPS_PER_CHECK) {
			for (let press = 0; press < TAB_STOPS_PER_CHECK; press++) {
				await this.page.keyboard.press("Alt+Tab");
			}
			if (await walk.evaluate((walk) => walk.cameBackRound)) return true;
		}

		return false;
	}

	private async loaded(abandoned: AbortSignal): Promise<Locator> {
		await this.page.goto(this.url, { signal: abandoned });
		const catalog = this.page.locator("[data-testid=catalog]");
		await catalog.waitFor({ signal: abandoned });

		return catalog;
	}

	private async captureUntil(abandoned: AbortSignal): Promise<Buffer> {
		const catalog = await this.loaded(abandoned);

		return settled(async () => {
			await painted(this.page);
			return catalog.screenshot({
				animations: "disabled",
				mask: [this.page.locator(MASKED_TEXT)],
				signal: abandoned,
			});
		});
	}

	/** Why `capture` does not match the baseline called `name`, or nothing when it
	 *  does. */
	mismatch(name: string, capture: Buffer): Promise<string | null> {
		return mismatch(name, capture, (baseline, actual) =>
			pixelDifference(this.browser, baseline, actual),
		);
	}

	async teardown(): Promise<void> {
		await this.opened.close();
	}
}

/** Runs in the page: each piece of text drawn under `root` that no element
 *  `masked` selects encloses. Text a visitor cannot see draws nothing. */
function textOutside(root: Element, masked: string): string[] {
	const outside: string[] = [];
	const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
	for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
		const text = node.textContent?.trim() ?? "";
		const holder = node.parentElement;
		if (text === "" || holder === null) continue;
		if (holder.closest(masked) !== null || !holder.checkVisibility()) continue;

		outside.push(text);
	}

	return outside;
}
