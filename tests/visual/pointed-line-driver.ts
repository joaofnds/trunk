import type { Locator, Page } from "playwright";
import { ROW_CREDIT } from "../../src/__tests__/helpers/diff-parts.js";
import { codeLine, gripOf } from "./code-lines.js";
import { selectedText } from "./text-selection.js";

export class PointedLine {
	constructor(
		private readonly page: Page,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
	) {}

	async pointAt(line: string, side?: string): Promise<void> {
		const cell = codeLine(this.viewport, line, side);
		const start = await cell.evaluate(
			(cell) => {
				const { left, top, height } = cell.getBoundingClientRect();
				return { x: left + 8, y: top + height / 2 };
			},
			undefined,
			{ signal: this.signal },
		);

		await this.page.mouse.move(start.x, start.y);

		await this.creditedLine()
			.filter({ hasText: line })
			.waitFor({ signal: this.signal });
		await this.authorName().waitFor({ signal: this.signal });
	}

	async leaveSideways(line: string): Promise<void> {
		const pane = await this.viewport.boundingBox({ signal: this.signal });
		const grip = await gripOf(codeLine(this.viewport, line), this.signal);
		if (!pane) throw new Error("The diff is not on screen.");

		await this.page.mouse.move(pane.x - 8, grip.y);
	}

	async flickOut(from: string, to: "below" | "above"): Promise<string> {
		const options = { signal: this.signal };
		const { x, y, exit } = await codeLine(this.viewport, from).evaluate(
			(cell, to) => {
				const pane = cell.closest("[data-code-selection]");
				if (!pane) throw new Error("The line is outside the code.");

				const { left, top, height } = cell.getBoundingClientRect();
				const code = pane.getBoundingClientRect();
				return {
					x: left + 8,
					y: top + height / 2,
					exit: to === "below" ? code.bottom - 4 : code.top - 4,
				};
			},
			to,
			options,
		);
		await this.page.mouse.move(x, y);
		await this.creditedLine().filter({ hasText: from }).waitFor(options);

		await this.page.mouse.move(x, exit);

		const line = await this.creditedLine().textContent(options);
		return line?.trimEnd() ?? "";
	}

	async wheel(distance: number): Promise<void> {
		const before = await this.viewport.evaluate((pane) => pane.scrollTop);
		await this.page.mouse.wheel(0, distance);
		await this.page.waitForFunction(
			({ pane, top }) => (pane?.scrollTop ?? 0) >= top,
			{ pane: await this.viewport.elementHandle(), top: before + distance },
			{ signal: this.signal },
		);
	}

	lineHoldingAuthor(): Promise<{ line: string; side: string } | null> {
		return this.authorName().evaluate(
			(name) => {
				const box = name.getBoundingClientRect();
				const holder = Array.from(
					document.querySelectorAll<HTMLElement>("[data-code-line]"),
				).find((cell) => {
					const row = cell.closest("[data-diff-line]")?.getBoundingClientRect();
					return (
						row &&
						row.left <= box.left &&
						box.right <= row.right &&
						Math.abs(row.top - box.top) < 1 &&
						Math.abs(row.bottom - box.bottom) < 1
					);
				});
				if (!holder) return null;

				return {
					line: holder.textContent?.trimEnd() ?? "",
					side: holder.dataset.codeLine ?? "",
				};
			},
			undefined,
			{ signal: this.signal },
		);
	}

	/** Whether the element that names `from`'s author also names `to`'s, and
	 *  has a layer of its own while it does. WebKit leaves dark lines on a
	 *  selection under a name it draws or erases on the code's own layer, which
	 *  no capture of a page shows. */
	async namesFromOneLayer(from: string, to: string): Promise<boolean> {
		await this.pointAt(from);
		const first = await this.authorName().elementHandle({
			signal: this.signal,
		});
		await this.pointAt(to);

		return this.authorName().evaluate(
			(name, first) =>
				name === first && getComputedStyle(name).willChange === "transform",
			first,
			{ signal: this.signal },
		);
	}

	async dragOntoAuthor(line: string, side?: string): Promise<string> {
		await this.pointAt(line, side);
		const start = await codeLine(this.viewport, line, side).boundingBox({
			signal: this.signal,
		});
		const name = await this.authorName().boundingBox({ signal: this.signal });
		if (!start || !name) throw new Error("The line shows no author's name.");

		const y = name.y + name.height / 2;
		await this.page.mouse.move(start.x + 1, y);
		await this.page.mouse.down();
		await this.page.mouse.move(name.x + name.width - 8, y, { steps: 8 });
		await this.page.mouse.up();

		return selectedText(this.page);
	}

	async dragLinesBackOntoAuthor(from: string, to: string): Promise<void> {
		await this.pointAt(from);
		const [start, end] = [
			await gripOf(codeLine(this.viewport, from), this.signal),
			await gripOf(codeLine(this.viewport, to), this.signal),
		];
		await this.page.mouse.move(start.x, start.y);
		await this.page.mouse.down();
		try {
			await this.page.mouse.move(end.x, end.y, { steps: 4 });
			const name = await this.authorName().boundingBox({
				signal: this.signal,
			});
			if (!name) throw new Error("The line shows no author's name.");

			const x = name.x + name.width - 8;
			await this.page.mouse.move(x, end.y);
			await this.page.mouse.move(x, name.y + name.height / 2);
		} finally {
			await this.page.mouse.up();
		}
	}

	private creditedLine(): Locator {
		return this.viewport.locator("[data-credited] [data-code-line]");
	}

	private authorName(): Locator {
		return this.viewport
			.locator(ROW_CREDIT)
			.filter({ visible: true, hasText: /\S/ });
	}
}
