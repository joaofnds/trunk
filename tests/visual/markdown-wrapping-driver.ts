import type { Locator, Page } from "playwright";
import {
	RENDERED_COLUMN,
	RENDERED_DIFF,
} from "../../src/__tests__/helpers/diff-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { isCutShort, rightOf } from "./measure-element.js";
import { chooseFromMore } from "./more-menu.js";
import { openRendered, showSideBySide } from "./rendered-markdown.js";
import type { Scene } from "./scene.js";

export function renderedInline(
	repo: RepoSpec,
	file: string,
): Scene<MarkdownWrapping> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await openRendered(app.page, file, signal);

		return new MarkdownWrapping(
			app.page,
			app.page.locator(RENDERED_DIFF),
			signal,
		);
	};
}

export function renderedSideBySide(
	repo: RepoSpec,
	file: string,
): Scene<MarkdownWrapping> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await openRendered(app.page, file, signal);
		await showSideBySide(app.page, signal);

		return new MarkdownWrapping(
			app.page,
			app.page.locator(RENDERED_COLUMN).last(),
			signal,
		);
	};
}

class MarkdownWrapping {
	constructor(
		private readonly page: Page,
		private readonly pane: Locator,
		private readonly signal: AbortSignal,
	) {}

	async wrapLines(): Promise<void> {
		await chooseFromMore(this.page, "Wrap Lines", this.signal);
	}

	/** How far the paragraph's box runs past the right edge of its pane. */
	async paragraphOverrun(): Promise<number> {
		const paragraph = await rightOf(this.pane.getByRole("paragraph"));
		const pane = await rightOf(this.pane);

		return Math.max(0, paragraph - pane);
	}

	async scrollsSideways() {
		return {
			pane: await isCutShort(this.pane),
			table: await isCutShort(this.pane.getByRole("table")),
			code: await isCutShort(this.pane.locator("pre")),
		};
	}
}
