import type { Locator, Page } from "playwright";
import { codeLine, gripOf } from "./code-lines.js";
import { commentOnHunk } from "./inline-review-driver.js";

export class CodeComments {
	constructor(
		private readonly page: Page,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
	) {}

	async dragOntoAction(line: string): Promise<void> {
		const grip = await gripOf(codeLine(this.viewport, line), this.signal);
		await this.page.mouse.move(grip.x, grip.y);
		await this.page.mouse.down();
		try {
			const box = await this.action().boundingBox({
				signal: this.signal,
			});
			if (!box) throw new Error("The held press shows no Comment action.");

			const x = box.x + box.width / 2;
			await this.page.mouse.move(x, grip.y, { steps: 4 });
			await this.page.mouse.move(x, box.y + box.height * 0.75, { steps: 4 });
		} finally {
			await this.page.mouse.up();
		}
	}

	actions(): Promise<string[]> {
		return this.action().allInnerTexts();
	}

	async openOnSelection(): Promise<string> {
		await this.action().click({ signal: this.signal });
		return this.viewport.getByRole("textbox").ariaSnapshot({
			signal: this.signal,
		});
	}

	addToHunk(text: string): Promise<void> {
		return commentOnHunk(this.viewport, text, this.signal);
	}

	private action(): Locator {
		return this.viewport.getByRole("button", {
			name: /^Comment on \d+ lines?$/,
		});
	}
}
