import type { Locator, Page } from "playwright";
import { codeLine } from "./code-lines.js";
import { painted } from "./settle.js";
import { tripleClick } from "./text-selection.js";

export class CodeSelection {
	constructor(
		private readonly page: Page,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
	) {}

	async pressBeyondEnd(line: string, beyond: number, side?: string) {
		const point = await codeLine(this.viewport, line, side).evaluate(
			(cell, beyond) => {
				const text = document.createRange();
				text.selectNodeContents(cell);
				const lineEnd = cell.querySelector("[data-line-end]");
				if (lineEnd) text.setEndBefore(lineEnd);
				const rects = Array.from(text.getClientRects()).filter(
					(rect) => rect.width,
				);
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

	async dragFromEndTo(from: string, to: string, beyond = 40, side?: string) {
		await this.pressBeyondEnd(from, beyond, side);
		const start = await codeLine(this.viewport, to, side).evaluate(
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

	async extendToEnd(line: string) {
		await this.page.keyboard.down("Shift");
		await this.pressBeyondEnd(line, 0);
		await this.release();
		await this.page.keyboard.up("Shift");
	}

	async scrollToEnd(line: string) {
		await this.viewport.evaluate(
			(viewport) => {
				let scroller: Element | null = viewport;
				while (
					scroller &&
					!/auto|scroll/.test(getComputedStyle(scroller).overflowY)
				) {
					scroller = scroller.parentElement;
				}
				if (!scroller) throw new Error("The code has no scroller.");

				scroller.scrollTop = scroller.scrollHeight;
			},
			undefined,
			{ signal: this.signal },
		);
		await codeLine(this.viewport, line).waitFor({ signal: this.signal });
	}

	tripleClickLine(line: string): Promise<string> {
		return tripleClick(this.page, codeLine(this.viewport, line), this.signal);
	}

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

	reach(): Promise<{ line: string; reachesEdge: boolean }[]> {
		return this.page.evaluate(() => {
			const selection = document.getSelection();
			const node = selection?.anchorNode;
			const element = node instanceof Element ? node : node?.parentElement;
			const anchor = element?.closest<HTMLElement>("[data-code-line]");
			if (!selection?.rangeCount || !anchor) return [];

			const range = selection.getRangeAt(0);
			const lane = anchor.dataset.codeLine ?? "";
			return Array.from(
				document.querySelectorAll<HTMLElement>("[data-code-line]"),
			)
				.filter(
					(cell) =>
						(cell.dataset.codeLine ?? "") === lane &&
						range.intersectsNode(cell),
				)
				.map((cell) => {
					const covered = document.createRange();
					covered.selectNodeContents(cell);
					if (
						covered.comparePoint(range.startContainer, range.startOffset) === 0
					) {
						covered.setStart(range.startContainer, range.startOffset);
					}
					if (covered.comparePoint(range.endContainer, range.endOffset) === 0) {
						covered.setEnd(range.endContainer, range.endOffset);
					}
					const right = Math.max(
						...Array.from(covered.getClientRects()).map((box) => box.right),
					);
					return {
						line: cell.textContent?.replace(/\s+$/, "") ?? "",
						reachesEdge: right >= cell.getBoundingClientRect().right - 1,
					};
				});
		});
	}

	styles(): Promise<
		{ text: string; ink: string; selectedInk: string; fillAlpha: number }[]
	> {
		return this.viewport.evaluate(
			(viewport) => {
				const selection = document.getSelection();
				const node = selection?.anchorNode;
				const element = node instanceof Element ? node : node?.parentElement;
				const anchor = element?.closest<HTMLElement>("[data-code-line]");
				if (!selection?.rangeCount || !anchor) {
					throw new Error("Nothing is selected in code.");
				}

				const range = selection.getRangeAt(0);
				const lane = anchor.dataset.codeLine ?? "";
				const cells = Array.from(
					viewport.querySelectorAll<HTMLElement>("[data-code-line]"),
				).filter(
					(cell) =>
						(cell.dataset.codeLine ?? "") === lane &&
						range.intersectsNode(cell),
				);
				const alpha = (color: string) =>
					Number(color.match(/\/\s*([\d.]+)\s*\)$/)?.[1] ?? 1);
				return cells
					.flatMap((cell) => [
						cell,
						...cell.querySelectorAll<HTMLElement>("[class*='syn-']"),
					])
					.map((piece) => {
						const selected = getComputedStyle(piece, "::selection");
						return {
							text: piece.textContent ?? "",
							ink: getComputedStyle(piece).color,
							selectedInk: selected.color,
							fillAlpha: alpha(selected.backgroundColor),
						};
					});
			},
			undefined,
			{ signal: this.signal },
		);
	}

	async fillTurns(token: string): Promise<string> {
		await this.page.waitForFunction(
			(token) => {
				const node = document.getSelection()?.anchorNode;
				const element = node instanceof Element ? node : node?.parentElement;
				if (!element) return false;

				const swatch = document.createElement("span");
				swatch.style.backgroundColor = `var(${token})`;
				document.body.append(swatch);
				const fill = getComputedStyle(swatch).backgroundColor;
				swatch.remove();
				return (
					getComputedStyle(element, "::selection").backgroundColor === fill
				);
			},
			token,
			{ signal: this.signal },
		);

		return this.page.evaluate(() => {
			const node = document.getSelection()?.anchorNode;
			const element = node instanceof Element ? node : node?.parentElement;
			if (!element) throw new Error("Nothing is selected.");

			return getComputedStyle(element, "::selection").backgroundColor;
		});
	}

	/** The screen's pixels a few points inside the right end of `line`'s cell
	 *  on `side`, "" for a one-column view, once the page has painted what it
	 *  last applied: WebKit draws a selection's change a frame after it. */
	async rowEnd(line: string, side: string): Promise<Buffer> {
		await painted(this.page);
		const box = await codeLine(this.viewport, line, side).evaluate(
			(cell) => {
				const { top, height } = cell.getBoundingClientRect();
				let right = cell.getBoundingClientRect().right;
				for (let clip = cell.parentElement; clip; clip = clip.parentElement) {
					if (getComputedStyle(clip).overflowX !== "visible") {
						right = Math.min(right, clip.getBoundingClientRect().right);
					}
				}
				return {
					x: Math.floor(right) - 6,
					y: Math.floor(top + height / 2) - 1,
				};
			},
			undefined,
			{ signal: this.signal },
		);
		return this.page.screenshot({
			clip: { x: box.x, y: box.y, width: 4, height: 2 },
		});
	}

	/** Resolves once the pixels {@link rowEnd} reads differ from `before`. A busy
	 *  machine paints a selection several frames after the drag that makes it, so
	 *  no count of frames says it is on screen. */
	async rowEndRepaints(line: string, side: string, before: Buffer) {
		while (before.equals(await this.rowEnd(line, side))) {
			this.signal.throwIfAborted();
		}
	}
}
