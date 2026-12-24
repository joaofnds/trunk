import type { Locator, Page } from "playwright";
import type { AppPage } from "./app-page.js";
import { chooseFromMore } from "./more-menu.js";
import { type ProseSelection, selectProse } from "./prose-selection.js";

export type DiffTextView = "inline" | "split" | "file" | "commit";

/** Reads and drives the code text of the diff open in `viewport`. */
export class DiffTextDriver {
	private readonly page: Page;

	constructor(
		private readonly app: AppPage,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
		/** Where the view's word wrap is turned on: the diff toolbar's More
		 *  menu, or the toggle the merge editor shows beside its sides. */
		private readonly wrapControl: "more" | "toggle" = "more",
	) {
		this.page = app.page;
	}

	/** Moves the app's window to the background, or brings it back, the way
	 *  the OS reports it to the app. */
	windowFocus(focused: boolean) {
		return this.app.emit(focused ? "tauri://focus" : "tauri://blur");
	}

	/** Resolves, with the color, once the selection's fill is the one `token`
	 *  holds. */
	async selectionFillTurns(token: string): Promise<string> {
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

	/** The first code cell showing `text`, on `side` when one is named. */
	private line(text: string, side?: string): Locator {
		const cell =
			side === undefined ? "[data-code-line]" : `[data-code-line="${side}"]`;
		return this.viewport.locator(cell).filter({ hasText: text }).first();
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

	/** The family each code cell draws in, beside the one the app's monospace
	 *  token names, each as the engine resolves it. */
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

	/** Turns word wrap on from the view's own control, as a reader does. */
	async wrap() {
		if (this.wrapControl === "more") {
			await chooseFromMore(this.page, "Wrap lines", this.signal);
		} else {
			await this.page
				.getByTitle("Toggle word wrap")
				.click({ signal: this.signal });
		}
		await this.viewport
			.locator(
				"[data-code-line]:is(.whitespace-pre-wrap, .whitespace-break-spaces), .whitespace-pre-wrap [data-code-line]",
			)
			.first()
			.waitFor({ signal: this.signal });
	}

	/** How many code cells the view shows, and the text of each one whose
	 *  line-break mark starts a line box of its own instead of ending the
	 *  line's last one. */
	marksOnTheirOwnLine(): Promise<{
		cells: number;
		wrapped: readonly string[];
	}> {
		return this.viewport.evaluate(
			(viewport) => {
				const cells = Array.from(viewport.querySelectorAll("[data-code-line]"));
				const wrapped = cells.filter((cell) => {
					const mark = cell.querySelector(".line-end");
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

	/** The text of each code cell the view cuts short with an ellipsis. */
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

	/** How wide the code's scroller lets a reader scroll, and how wide the
	 *  code surface inside it is laid out. */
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

	/** Holds the pointer down `beyond` pixels right of the end of `line`'s
	 *  text, the first half of a reader starting a selection there. */
	async pressBeyondEnd(line: string, beyond: number, side?: string) {
		const point = await this.line(line, side).evaluate(
			(cell, beyond) => {
				const text = document.createRange();
				text.selectNodeContents(cell);
				const lineEnd = cell.querySelector(".line-end");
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

	/** The line the diff names the author of. */
	private creditedLine(): Locator {
		return this.viewport.locator(".credited-line [data-code-line]");
	}

	/** The author's name the diff shows beside the line it credits. */
	private authorName(): Locator {
		return this.viewport
			.locator(".row-credit")
			.filter({ visible: true, hasText: /\S/ });
	}

	/** Takes the pointer out of the code to the left, across no other line. */
	async leaveSideways(line: string): Promise<void> {
		const pane = await this.viewport.boundingBox({ signal: this.signal });
		const grip = await this.grip(line);
		if (!pane) throw new Error("The diff is not on screen.");

		await this.page.mouse.move(pane.x - 8, grip.y);
	}

	/** Points at the start of `line`, on `side` when one is named, and waits for
	 *  the diff to name its author. */
	async pointAt(line: string, side?: string): Promise<void> {
		const cell = this.line(line, side);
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

	/** The line whose own box holds the whole author's name, with the side it is
	 *  on, or null where the name lies across lines or outside them. */
	lineHoldingAuthor(): Promise<{ line: string; side: string } | null> {
		return this.authorName().evaluate(
			(name) => {
				const box = name.getBoundingClientRect();
				const holder = Array.from(
					document.querySelectorAll<HTMLElement>("[data-code-line]"),
				).find((cell) => {
					const row = cell.closest(".diff-line")?.getBoundingClientRect();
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

	/** Scrolls the code down by `distance` with the wheel, the pointer staying
	 *  where it is. */
	async wheel(distance: number): Promise<void> {
		const before = await this.viewport.evaluate((pane) => pane.scrollTop);
		await this.page.mouse.wheel(0, distance);
		await this.page.waitForFunction(
			({ pane, top }) => (pane?.scrollTop ?? 0) >= top,
			{ pane: await this.viewport.elementHandle(), top: before + distance },
			{ signal: this.signal },
		);
	}

	/** Drags from the start of `line`'s text onto the author's name beside it,
	 *  and reads what that selected. */
	async dragOntoAuthor(line: string, side?: string): Promise<string> {
		await this.pointAt(line, side);
		const start = await this.line(line, side).boundingBox({
			signal: this.signal,
		});
		const name = await this.authorName().boundingBox({ signal: this.signal });
		if (!start || !name) throw new Error("The line shows no author's name.");

		const y = name.y + name.height / 2;
		await this.page.mouse.move(start.x + 1, y);
		await this.page.mouse.down();
		await this.page.mouse.move(name.x + name.width - 8, y, { steps: 8 });
		await this.release();

		return this.page.evaluate(() => document.getSelection()?.toString() ?? "");
	}

	/** Points at `from`, then flicks the pointer out of the code in one move, to
	 *  the empty space under the last line or above the code and out of the pane,
	 *  and reads the line that keeps its author's name. */
	async flickOut(from: string, to: "below" | "above"): Promise<string> {
		const options = { signal: this.signal };
		const { x, y, exit } = await this.line(from).evaluate(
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

	/** The selection's Comment action. */
	private commentAction(): Locator {
		return this.viewport.getByRole("button", {
			name: /^Comment on \d+ lines?$/,
		});
	}

	/** The middle of the line number of `line`. */
	private grip(line: string): Promise<{ x: number; y: number }> {
		return this.line(line).evaluate(
			(cell) => {
				const rect = cell
					.closest(".diff-line")
					?.querySelector("[data-gutter-grip]")
					?.getBoundingClientRect();
				if (!rect) throw new Error("The line has no line-number grip.");
				return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
			},
			undefined,
			{ signal: this.signal },
		);
	}

	/** Selects lines from the line number of `from` down to `to`, then brings
	 *  the held pointer back up onto the author's name beside `from`. */
	async dragLinesBackOntoAuthor(from: string, to: string): Promise<void> {
		await this.pointAt(from);
		const [start, end] = [await this.grip(from), await this.grip(to)];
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

	/** Presses the line number of `line`, as a reader starting a range, moves
	 *  the held pointer onto the lower half of the selection's Comment action,
	 *  which hangs over the next line, and releases there. */
	async dragOntoCommentAction(line: string): Promise<void> {
		const grip = await this.grip(line);
		await this.page.mouse.move(grip.x, grip.y);
		await this.page.mouse.down();
		try {
			const box = await this.commentAction().boundingBox({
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

	/** The names of the selection's Comment actions the diff shows now. */
	commentActions(): Promise<string[]> {
		return this.commentAction().allInnerTexts();
	}

	/** Clicks the selection's Comment action where a pointer lands on it, and
	 *  reads the field of the comment it opens, as an accessibility tree. */
	async commentOnSelection(): Promise<string> {
		await this.commentAction().click({ signal: this.signal });
		return this.viewport.getByRole("textbox").ariaSnapshot({
			signal: this.signal,
		});
	}

	release() {
		return this.page.mouse.up();
	}

	/** Drags across the first `text` on the page outside the code, such as a
	 *  comment's body, and reads the selection it leaves. */
	selectProse(text: string): Promise<ProseSelection> {
		return selectProse(
			this.page,
			this.page.getByText(text, { exact: true }).first(),
			this.signal,
		);
	}

	/** Comments on the first hunk with `text`, which may hold several
	 *  paragraphs, and waits for its card to show the text's last paragraph. */
	async commentOnHunk(text: string): Promise<void> {
		const options = { signal: this.signal };
		await this.viewport
			.getByRole("button", { name: "Comment Hunk", exact: true })
			.click(options);
		await this.viewport
			.getByRole("textbox", { name: "Comment", exact: true })
			.fill(text, options);
		await this.viewport
			.getByRole("button", { name: "Add comment", exact: true })
			.click(options);
		await this.viewport
			.getByText(text.split("\n").at(-1) ?? text, { exact: true })
			.waitFor(options);
	}

	/** Clicks three times on the first `text` outside the code, the way a
	 *  reader selects a paragraph, and reads what it selected. */
	tripleClickProse(text: string): Promise<string> {
		return this.tripleClick(
			this.viewport.getByText(text, { exact: true }).first(),
		);
	}

	/** Clicks three times on the code of `line`, the way a reader selects a
	 *  line, and reads what it selected. */
	tripleClickLine(line: string): Promise<string> {
		return this.tripleClick(this.line(line));
	}

	private async tripleClick(target: Locator): Promise<string> {
		await target.click({
			clickCount: 3,
			position: { x: 8, y: 4 },
			signal: this.signal,
		});
		return this.page.evaluate(() => document.getSelection()?.toString() ?? "");
	}

	/** Scrolls the code to its last row, as a reader does with the wheel, and
	 *  waits for `line` to show. */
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
		await this.line(line).waitFor({ signal: this.signal });
	}

	/** Extends the selection to the end of `line`'s text with a shift press, the
	 *  way a reader carries a selection past what one drag reaches. */
	async extendToEnd(line: string) {
		await this.page.keyboard.down("Shift");
		await this.pressBeyondEnd(line, 0);
		await this.release();
		await this.page.keyboard.up("Shift");
	}

	/** Selects from `beyond` pixels past the end of `from`'s text to the start of `to`'s, the
	 *  way a reader drags, on `side` when one is named. */
	async dragFromEndTo(from: string, to: string, beyond = 40, side?: string) {
		await this.pressBeyondEnd(from, beyond, side);
		const start = await this.line(to, side).evaluate(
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

	/** For each line of the side the selection started on that it covers, top
	 *  to bottom: the line's text and whether the selection's boxes on it
	 *  reach the right edge of its code cell. */
	selectionReach(): Promise<{ line: string; reachesEdge: boolean }[]> {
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

	/** For each piece of the selection's side that draws its own color, the
	 *  color its text draws in and the color and fill the engine resolves for
	 *  it under a selection. */
	selectionStyles(): Promise<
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

	/** The screen's pixels a few points inside the right end of `line`'s cell
	 *  on `side`, "" for a one-column view, once the page has painted what it
	 *  last applied: WebKit draws a selection's change a frame after it. */
	async rowEnd(line: string, side: string): Promise<Buffer> {
		await this.page.evaluate(
			() =>
				new Promise<void>((painted) =>
					requestAnimationFrame(() => requestAnimationFrame(() => painted())),
				),
		);
		const box = await this.viewport
			.locator(`[data-code-line="${side}"]`)
			.filter({ hasText: line })
			.first()
			.evaluate(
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
