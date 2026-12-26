import type { Locator } from "playwright";

export class CodeLayout {
	constructor(
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
	) {}

	codeFamilies(): Promise<{ drawn: readonly string[]; token: string }> {
		return this.viewport.evaluate(
			(viewport) => {
				const swatch = document.createElement("span");
				swatch.style.fontFamily = "var(--font-mono)";
				document.body.append(swatch);
				const token = getComputedStyle(swatch).fontFamily;
				swatch.remove();

				const cells = Array.from(viewport.querySelectorAll("[data-code-line]"));
				const families = cells.map((cell) => getComputedStyle(cell).fontFamily);
				return { drawn: Array.from(new Set(families)), token };
			},
			undefined,
			{ signal: this.signal },
		);
	}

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
					Object.entries(starts).map(([lane, lefts]) => [
						lane,
						Array.from(lefts),
					]),
				);
			},
			undefined,
			{ signal: this.signal },
		);
	}

	/** The text of each code cell whose line has no empty box as tall as the
	 *  line and aligned to its top. WebKit before 26d81a109e paints a
	 *  selection only as tall as the boxes on a line, so without one the band
	 *  stops short of the next line. */
	linesWithoutFullHeightBox(): Promise<string[]> {
		return this.viewport.evaluate(
			(viewport) =>
				Array.from(viewport.querySelectorAll<HTMLElement>("[data-code-line]"))
					.filter((cell) => {
						const box = getComputedStyle(cell, "::before");
						return (
							box.content === "none" ||
							box.display !== "inline-block" ||
							box.verticalAlign !== "top" ||
							box.height !== getComputedStyle(cell).lineHeight
						);
					})
					.map((cell) => cell.textContent?.trimEnd() ?? ""),
			undefined,
			{ signal: this.signal },
		);
	}

	linesCut(): Promise<string[]> {
		return this.viewport.evaluate(
			(viewport) =>
				Array.from(viewport.querySelectorAll<HTMLElement>("[data-code-line]"))
					.filter((cell) =>
						[cell, ...cell.querySelectorAll<HTMLElement>("*")].some(
							(box) =>
								getComputedStyle(box).textOverflow === "ellipsis" &&
								box.scrollWidth > box.clientWidth,
						),
					)
					.map((cell) => cell.textContent?.trimEnd() ?? ""),
			undefined,
			{ signal: this.signal },
		);
	}

	marksOnTheirOwnLine(): Promise<{
		cells: number;
		wrapped: readonly string[];
	}> {
		return this.viewport.evaluate(
			(viewport) => {
				const cells = Array.from(viewport.querySelectorAll("[data-code-line]"));
				const wrapped = cells.filter((cell) => {
					const mark = cell.querySelector("[data-line-end]");
					if (!mark) throw new Error("A code cell has no line-break mark.");

					const text = document.createRange();
					text.selectNodeContents(cell);
					text.setEndBefore(mark);
					const boxes = Array.from(text.getClientRects()).filter(
						(box) => box.width,
					);
					const last = boxes.at(-1);
					if (!last) return false;

					const markTop = mark.getClientRects()[0]?.top ?? last.top;
					return Math.round(markTop) > Math.round(last.top);
				});
				return {
					cells: cells.length,
					wrapped: wrapped.map((cell) => cell.textContent?.trimEnd() ?? ""),
				};
			},
			undefined,
			{ signal: this.signal },
		);
	}

	scrollExtent(): Promise<{ scrollWidth: number; surfaceWidth: number }> {
		return this.viewport.evaluate(
			(viewport) => {
				const surface = viewport.querySelector("[data-code-selection]");
				let scroller = surface?.parentElement;
				while (
					scroller &&
					!/auto|scroll/.test(getComputedStyle(scroller).overflowX)
				) {
					scroller = scroller.parentElement;
				}
				if (!surface || !scroller) {
					throw new Error("The code surface has no scroller.");
				}

				return {
					scrollWidth: scroller.scrollWidth,
					surfaceWidth: Math.ceil(surface.getBoundingClientRect().width),
				};
			},
			undefined,
			{ signal: this.signal },
		);
	}
}
