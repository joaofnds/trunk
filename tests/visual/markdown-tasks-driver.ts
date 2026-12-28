import type { Locator } from "playwright";
import { RENDERED_DIFF } from "../../src/__tests__/helpers/diff-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { captureColorLine } from "./color-line.js";
import { centerOf } from "./measure-element.js";
import { openRendered } from "./rendered-markdown.js";
import type { Scene } from "./scene.js";

export function renderedTasks(
	repo: RepoSpec,
	file: string,
): Scene<MarkdownTasks> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await openRendered(app.page, file, signal);

		return new MarkdownTasks(app.page.locator(RENDERED_DIFF), signal);
	};
}

class MarkdownTasks {
	constructor(
		private readonly document: Locator,
		private readonly signal: AbortSignal,
	) {}

	/** The left edge of each line the item's text takes. */
	async lineStarts(text: string): Promise<number[]> {
		const lines = await linesOf(this.item(text), text);

		return lines.map(({ left }) => left);
	}

	/** How far the middle of the box stands from the middle of the first line. */
	async boxOffLine(text: string): Promise<number> {
		const lines = await linesOf(this.item(text), text);
		const box = await centerOf(this.box(text));

		return Math.abs(box.y - (lines[0]?.middle ?? Number.NaN));
	}

	async colorInsideBox(text: string): Promise<string | undefined> {
		return this.colorAt(await centerOf(this.box(text)));
	}

	async colorLeftOfBox(text: string): Promise<string | undefined> {
		const { x, y } = await centerOf(this.box(text));

		return this.colorAt({ x: x - 12, y });
	}

	private async colorAt({ x, y }: { x: number; y: number }) {
		const [color] = await captureColorLine(
			this.document.page(),
			{ x, y, width: 1, height: 1 },
			this.signal,
		);

		return color;
	}

	private box(text: string): Locator {
		return this.item(text).getByRole("checkbox");
	}

	private item(text: string): Locator {
		return this.document.getByRole("listitem").filter({ hasText: text });
	}
}

function linesOf(item: Locator, text: string) {
	return item.evaluate((element, text) => {
		const texts = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
		while (texts.nextNode()) {
			const start = texts.currentNode.nodeValue?.indexOf(text) ?? -1;
			if (start < 0) continue;

			const range = document.createRange();
			range.setStart(texts.currentNode, start);
			range.setEnd(texts.currentNode, start + text.length);

			return Array.from(range.getClientRects(), ({ left, top, bottom }) => ({
				left,
				middle: (top + bottom) / 2,
			}));
		}

		throw new Error(`No text of the item reads "${text}".`);
	}, text);
}
