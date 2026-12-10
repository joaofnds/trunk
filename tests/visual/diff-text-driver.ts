import type { Locator, Page } from "playwright";

export type DiffTextView = "inline" | "split" | "file";

/** Reads and drives the code text of the diff open in `viewport`. */
export class DiffTextDriver {
	constructor(
		private readonly page: Page,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
	) {}

	private line(text: string): Locator {
		return this.viewport
			.locator(".diff-line-content")
			.filter({ hasText: text })
			.first();
	}

	/** The distinct x each column of code starts at, keyed by the column's
	 *  side: "" for a one-column view, "old" or "new" for a split one. */
	codeStarts(): Promise<Record<string, number[]>> {
		return this.viewport.evaluate(
			(viewport) => {
				const starts: Record<string, Set<number>> = {};
				for (const cell of viewport.querySelectorAll<HTMLElement>(
					"[data-code-line]",
				)) {
					const lane = cell.dataset.codeLine ?? "";
					const left =
						Math.round(cell.getBoundingClientRect().left * 100) / 100;
					starts[lane] ??= new Set();
					starts[lane].add(left);
				}
				return Object.fromEntries(
					Object.entries(starts).map(([lane, lefts]) => [lane, [...lefts]]),
				);
			},
			undefined,
			{ signal: this.signal },
		);
	}

	/** Holds the pointer down `beyond` pixels right of the end of `line`'s
	 *  text, the first half of a reader starting a selection there. */
	async pressBeyondEnd(line: string, beyond: number) {
		const point = await this.line(line).evaluate(
			(cell, beyond) => {
				const text = document.createRange();
				text.selectNodeContents(cell);
				const rects = [...text.getClientRects()].filter((rect) => rect.width);
				const right = Math.max(...rects.map((rect) => rect.right));
				const { top, height } = cell.getBoundingClientRect();
				return { x: right + beyond, y: top + height / 2 };
			},
			beyond,
			{ signal: this.signal },
		);

		await this.page.mouse.move(point.x, point.y);
		await this.page.mouse.down();
	}

	release() {
		return this.page.mouse.up();
	}

	/** Selects from past the end of `from`'s text to the start of `to`'s, the
	 *  way a reader drags. */
	async dragFromEndTo(from: string, to: string) {
		await this.pressBeyondEnd(from, 40);
		const start = await this.line(to).evaluate(
			(cell) => {
				const { left, top, height } = cell.getBoundingClientRect();
				return { x: left + 1, y: top + height / 2 };
			},
			undefined,
			{ signal: this.signal },
		);
		await this.page.mouse.move(start.x, start.y, { steps: 8 });
		await this.release();
	}

	/** The text a copy of the current selection puts on the clipboard. */
	copy(): Promise<string> {
		return this.page.evaluate(() => {
			const selection = document.getSelection();
			const node = selection?.anchorNode;
			const target = node instanceof Element ? node : node?.parentElement;
			if (!selection || !target) return "";

			const clipboardData = new DataTransfer();
			const copy = new ClipboardEvent("copy", {
				clipboardData,
				bubbles: true,
				cancelable: true,
			});
			target.dispatchEvent(copy);
			return copy.defaultPrevented
				? clipboardData.getData("text/plain")
				: selection.toString();
		});
	}

	/** The line the selection starts from and the column in it, counted in
	 *  the characters the line shows. */
	anchor(): Promise<{ line: string; column: number } | null> {
		return this.page.evaluate(() => {
			const selection = document.getSelection();
			const node = selection?.anchorNode;
			const element = node instanceof Element ? node : node?.parentElement;
			const cell = element?.closest("[data-code-line]");
			if (!selection || !node || !cell) return null;

			const before = document.createRange();
			before.setStart(cell, 0);
			before.setEnd(node, selection.anchorOffset);
			return {
				line: cell.textContent?.replace(/\s+$/, "") ?? "",
				column: before.toString().length,
			};
		});
	}
}
