import type { Locator, Page } from "playwright";
import {
	RENDERED_BLOCK,
	RENDERED_COLUMN,
	RENDERED_DIFF,
} from "../../src/__tests__/helpers/diff-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { type ColorRun, captureColorLine, colorRuns } from "./color-line.js";
import { extentOf, leftOf, rightOf, styleOf } from "./measure-element.js";
import type { Scene } from "./scene.js";
import { tokenColor } from "./token-color.js";
import { openUnstagedFile } from "./unstaged-file.js";

export function changesInline(
	repo: RepoSpec,
	file: string,
): Scene<MarkdownTints> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await openRendered(app.page, file, signal);

		return new MarkdownTints(app.page, app.page.locator(RENDERED_DIFF), signal);
	};
}

export function newSideOfSplit(
	repo: RepoSpec,
	file: string,
): Scene<MarkdownTints> {
	return async (app, signal) => {
		const { page } = app;
		await app.openRepository(repo, signal);
		await openRendered(page, file, signal);
		await page
			.getByRole("button", { name: "Side-by-side view", exact: true })
			.click({ signal });

		return new MarkdownTints(
			page,
			page.locator(RENDERED_COLUMN).last(),
			signal,
		);
	};
}

async function openRendered(page: Page, file: string, signal: AbortSignal) {
	await openUnstagedFile(page, file, signal);
	await page
		.getByRole("button", { name: "Show rendered markdown", exact: true })
		.click({ signal });
}

class MarkdownTints {
	constructor(
		private readonly page: Page,
		private readonly document: Locator,
		private readonly signal: AbortSignal,
	) {}

	async word(text: string) {
		const word = this.document.getByText(text, { exact: true });

		return {
			line: await styleOf(word, "text-decoration-line"),
			lineColor: await styleOf(word, "text-decoration-color"),
			thickness: await styleOf(word, "text-decoration-thickness"),
			color: await styleOf(word, "color"),
		};
	}

	colorOf(token: string): Promise<string> {
		return tokenColor(this.page, token);
	}

	/** The colors along the top of the item, across its whole block, where no
	 *  letter reaches. */
	async acrossBlock(item: string): Promise<ColorRun[]> {
		const block = await extentOf(
			this.document.locator(RENDERED_BLOCK).filter({ hasText: item }),
		);
		return this.colorsAcross(this.item(item), block);
	}

	/** The colors between the edge of the mark around the picture and the
	 *  picture, in the picture's top row. */
	async leftOfPicture(name: string): Promise<ColorRun[]> {
		const picture = this.document.getByAltText(name);
		const markLeft = await leftOf(this.markAround(picture));
		const pictureLeft = await leftOf(picture);

		return this.colorsAcross(picture, {
			left: markLeft,
			width: Math.floor(pictureLeft) - markLeft,
		});
	}

	lineOverPicture(name: string): Promise<string> {
		return styleOf(
			this.markAround(this.document.getByAltText(name)),
			"text-decoration-line",
		);
	}

	async textEdges(item: string) {
		const box = this.item(item);
		const right = await rightOf(box);
		const padding = await styleOf(box, "padding-right");

		return {
			left: await leftOf(box),
			right: right - Number.parseFloat(padding),
		};
	}

	private async colorsAcross(
		item: Locator,
		{ left, width }: { readonly left: number; readonly width: number },
	): Promise<ColorRun[]> {
		await item.scrollIntoViewIfNeeded({ signal: this.signal });
		const { top } = await extentOf(item);
		const line = { x: left, y: Math.ceil(top), width, height: 1 };

		return colorRuns(await captureColorLine(this.page, line, this.signal));
	}

	private markAround(picture: Locator): Locator {
		return picture.locator("xpath=..");
	}

	private item(text: string): Locator {
		return this.document.getByRole("listitem").filter({ hasText: text });
	}
}
