import type { Page } from "playwright";
import type {
	RepositoryReviews,
	Thread,
} from "../../src/lib/command-replies.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { type ProseSelection, selectProse } from "./prose-selection.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

const MARKDOWN = ".rendered-diff";
const EDITOR = '.comment-composer textarea[aria-label="Comment"]';
const COMMENT_PREVIEW = ".comment-editor-preview";
const COMPOSER_FOOTER = ".composer-footer";

/** The diff of the unstaged Markdown `file`. */
export function markdownDiff(
	repo: RepoSpec,
	file: string,
): Scene<MarkdownCommentDriver> {
	return async (app, signal) => {
		await app.resize(1200, 800);
		const path = await app.openRepository(repo, signal);
		await openUnstagedFile(app.page, file, signal);

		return new MarkdownCommentDriver(
			app.page,
			async () => {
				const reviews = await app.invoke<RepositoryReviews>("read_reviews", {
					path,
				});
				return reviews.active?.threads ?? [];
			},
			signal,
		);
	};
}

export class MarkdownCommentDriver {
	constructor(
		private readonly page: Page,
		readonly threads: () => Promise<readonly Thread[]>,
		private readonly signal: AbortSignal,
	) {}

	private get editor() {
		return this.page.getByRole("textbox", { name: "Comment", exact: true });
	}

	private get markdown() {
		return this.page.locator(MARKDOWN);
	}

	private button(name: string) {
		return this.page.getByRole("button", { name, exact: true });
	}

	actionGroupLayout(scope: "File" | "Hunk") {
		return this.page
			.getByRole("group", { name: `${scope} actions`, exact: true })
			.evaluate(
				(group) => {
					const row = group.closest(".toolbar, .hunk-toolbar");
					if (!row) throw new Error("Action group has no header row");

					const rowBox = row.getBoundingClientRect();
					const background = getComputedStyle(group, "::before");
					const buttons = Array.from(group.querySelectorAll("button"));
					const boxes = buttons.map((button) => button.getBoundingClientRect());
					const last = boxes.at(-1);
					if (!last) throw new Error("Action group has no buttons");

					const close = row.querySelector('[aria-label="Close diff"]');
					const closeBox = close?.getBoundingClientRect();
					const nextBoxes = boxes.slice(1);
					const transparent = "rgba(0, 0, 0, 0)";
					const sides = ["top", "right", "bottom", "left"];
					return {
						sharedSurface:
							background.height === "20px" &&
							background.backgroundColor !== transparent &&
							background.opacity !== "0",
						flatButtons: buttons
							.map((button) => getComputedStyle(button))
							.every(
								(style) =>
									style.backgroundColor === transparent &&
									sides.every(
										(side) =>
											style.getPropertyValue(`border-${side}-width`) ===
												"0px" ||
											style.getPropertyValue(`border-${side}-color`) ===
												transparent,
									) &&
									style.outlineStyle === "none" &&
									style.boxShadow === "none",
							),
						topInset: Math.min(...boxes.map((box) => box.top - rowBox.top)),
						bottomInset: Math.min(
							...boxes.map((box) => rowBox.bottom - box.bottom),
						),
						endInset: rowBox.right - last.right,
						gaps: nextBoxes.map((box, index) => box.left - boxes[index].right),
						gapsAreInactive: nextBoxes.every((box, index) => {
							const x = (boxes[index].right + box.left) / 2;
							const y = (box.top + box.bottom) / 2;

							return !document.elementFromPoint(x, y)?.closest("button");
						}),
						closeBesideActions:
							closeBox != null &&
							closeBox.left - last.right === 12 &&
							closeBox.top < last.bottom &&
							closeBox.bottom > last.top,
						targets: boxes.map(({ width, height }) => ({ width, height })),
					};
				},
				undefined,
				{ signal: this.signal },
			);
	}

	async showSplit(): Promise<void> {
		await this.page
			.getByTitle("Side-by-side view")
			.click({ signal: this.signal });
	}

	async narrowDiffPane(width: number): Promise<void> {
		await this.page.locator(".toolbar-container").evaluate(
			(toolbar, width) => {
				const pane = toolbar.parentElement;
				if (!pane) throw new Error("Toolbar has no diff pane");
				pane.style.width = `${width}px`;
			},
			width,
			{ signal: this.signal },
		);
	}

	async resize(width: number, height: number): Promise<void> {
		await this.page.setViewportSize({ width, height });
		await this.page.evaluate(
			() =>
				new Promise<void>((painted) => {
					requestAnimationFrame(() => requestAnimationFrame(() => painted()));
				}),
		);
	}

	async showRendered(lastParagraph: string): Promise<void> {
		await this.page
			.getByTitle("Show rendered markdown", { exact: true })
			.click({
				signal: this.signal,
			});
		await this.markdown
			.getByText(lastParagraph, { exact: true })
			.first()
			.waitFor({
				state: "attached",
				signal: this.signal,
			});
	}

	/** Drags across the rendered `text` and reads the selection it leaves. */
	selectRendered(text: string): Promise<ProseSelection> {
		return selectProse(
			this.page,
			this.markdown.getByText(text, { exact: true }).first(),
			this.signal,
		);
	}

	async showsSplit(): Promise<boolean> {
		const missing = await this.markdown
			.getByText("Not present at this revision")
			.count();
		return missing === 1;
	}

	renderedLayout(): Promise<"inline" | "split"> {
		return this.markdown.evaluate((viewport) =>
			viewport.querySelector(".split-columns") ? "split" : "inline",
		);
	}

	/** Where each split column puts its blocks, down the page. */
	splitRows() {
		return this.markdown.evaluate((viewport) => {
			const rowsOf = (side: "left" | "right") =>
				Array.from(
					viewport.querySelectorAll(`.split-cell[data-side="${side}"]`),
				).map((cell) => {
					const { top, height } = cell.getBoundingClientRect();
					return { top, height };
				});
			return { left: rowsOf("left"), right: rowsOf("right") };
		});
	}

	async commentOnFile(): Promise<void> {
		await this.button("Comment File").click({ signal: this.signal });
		await this.editor.waitFor({ state: "attached", signal: this.signal });
	}

	async commentOnHunk(): Promise<string> {
		await this.button("Comment Hunk").click({ signal: this.signal });
		return this.rangeLabel();
	}

	rangeLabel() {
		return this.editor.evaluate(
			(field) =>
				field
					.closest("fieldset")
					?.querySelector("header")
					?.textContent?.trim() ?? "",
		);
	}

	composerBetween(afterText: string, beforeText: string) {
		return this.editor.evaluate(
			(field, { afterText, beforeText }) => {
				const viewport = field.closest(".rendered-diff");
				const card = field.closest("fieldset")?.getBoundingClientRect();
				const blocks = Array.from(
					viewport?.querySelectorAll(".rendered-block") ?? [],
				);
				const after = blocks.find((block) =>
					block.textContent?.includes(afterText),
				);
				const before = blocks.find(
					(block) => block.textContent?.trim() === beforeText,
				);
				return Boolean(
					card &&
						after &&
						before &&
						after.getBoundingClientRect().bottom <= card.top &&
						card.bottom <= before.getBoundingClientRect().top,
				);
			},
			{ afterText, beforeText },
		);
	}

	async write(text: string): Promise<void> {
		await this.editor.fill(text, { signal: this.signal });
	}

	draft() {
		return this.editor.inputValue({ signal: this.signal });
	}

	writerLines() {
		return this.editor.evaluate((field) => {
			const style = getComputedStyle(field);
			const padding =
				Number.parseFloat(style.paddingTop) +
				Number.parseFloat(style.paddingBottom);
			return (
				(field.clientHeight - padding) / Number.parseFloat(style.lineHeight)
			);
		});
	}

	readMarkdownToEnd() {
		return this.scrollToEnd(MARKDOWN);
	}

	cardTop() {
		return this.editor.evaluate(
			(field) => field.closest("fieldset")?.getBoundingClientRect().top,
		);
	}

	headingAndActionsFit() {
		return this.editor.evaluate((field) => {
			const card = field.closest("fieldset");
			const heading = card?.querySelector("header");
			const footer = card?.parentElement;
			if (!card || !heading || !footer) return false;

			const bounds = card.getBoundingClientRect();
			const scrollport = footer.getBoundingClientRect();
			if (
				bounds.top < Math.max(0, scrollport.top) ||
				bounds.bottom > Math.min(innerHeight, scrollport.bottom) ||
				bounds.left < scrollport.left ||
				bounds.right > scrollport.right
			) {
				return false;
			}

			return [heading, ...card.querySelectorAll("footer button")].every(
				(control) => {
					const { left, right, top, bottom } = control.getBoundingClientRect();
					const contained =
						left >= bounds.left &&
						right <= bounds.right &&
						top >= bounds.top &&
						bottom <= bounds.bottom;
					if (control.matches(":disabled")) return contained;

					return (
						contained &&
						control.contains(
							document.elementFromPoint((left + right) / 2, (top + bottom) / 2),
						)
					);
				},
			);
		});
	}

	readDraftToEnd() {
		return this.scrollToEnd(EDITOR);
	}

	reachFooterActions() {
		return this.scrollToEnd(COMPOSER_FOOTER);
	}

	async previewDraftToEnd(lastParagraph: string) {
		await this.button("Preview").click({ signal: this.signal });
		const preview = this.page.locator(COMMENT_PREVIEW);
		await preview.getByText(lastParagraph, { exact: true }).waitFor({
			state: "attached",
			signal: this.signal,
		});

		await this.page.keyboard.press("End");
		return this.waitForScrollEnd(COMMENT_PREVIEW);
	}

	wrapsActionsWithoutClipping() {
		return this.editor.evaluate((field) => {
			const buttons = Array.from(
				field.closest("fieldset")?.querySelectorAll("footer button") ?? [],
			);
			const fits = buttons.every(
				(button) =>
					button.scrollHeight <= button.clientHeight &&
					button.scrollWidth <= button.clientWidth,
			);
			const wraps = buttons.some((button) => {
				const label = document.createRange();
				label.selectNodeContents(button);
				return (
					new Set(Array.from(label.getClientRects()).map((rect) => rect.top))
						.size > 1
				);
			});
			return fits && wraps;
		});
	}

	async returnToWriting(): Promise<void> {
		await this.page.keyboard.press("Tab");
		await this.page.keyboard.press("Enter");
		await this.editor.waitFor({ signal: this.signal });
	}

	async submit(): Promise<void> {
		await this.closeWith("Add comment");
	}

	async cancel(): Promise<void> {
		await this.closeWith("Cancel");
	}

	private async scrollToEnd(selector: string): Promise<number> {
		const surface = this.page.locator(selector);
		await surface.evaluate((viewport) => {
			viewport.scrollTop = 0;
		});
		await surface.hover({
			signal: this.signal,
			...(selector === COMPOSER_FOOTER && { position: { x: 2, y: 2 } }),
		});
		await this.page.mouse.wheel(0, 4_000);

		return this.waitForScrollEnd(selector);
	}

	private async waitForScrollEnd(selector: string): Promise<number> {
		// Wheel delivery is asynchronous. Wait for the real scroller to reach
		// its end, which a clipped or zero-height surface cannot do.
		const result = await this.page.waitForFunction(
			(selector) => {
				const viewport = document.querySelector(selector);
				if (!viewport?.clientHeight || viewport.scrollTop <= 0) return false;

				return viewport.scrollHeight -
					viewport.clientHeight -
					viewport.scrollTop <=
					1
					? viewport.scrollTop
					: false;
			},
			selector,
			{ signal: this.signal },
		);
		try {
			return Number(await result.jsonValue());
		} finally {
			await result.dispose();
		}
	}

	private async closeWith(action: string): Promise<void> {
		await this.button(action).click({ signal: this.signal });
		await this.editor.waitFor({ state: "detached", signal: this.signal });
		await this.markdown.waitFor({ signal: this.signal });
	}
}
