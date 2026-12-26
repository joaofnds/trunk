import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { openContextMenu, textOf } from "./dom.js";

const SHOW_RENDERED = 'button[aria-label="Show rendered markdown"]';
const SHOW_SOURCE = 'button[aria-label="Show source"]';
const SHOW_FULL_FILE = 'button[aria-label="Show full file"]';
const SHOW_HUNKS = 'button[aria-label="Show hunks"]';
const SHOW_SIDE_BY_SIDE = 'button[aria-label="Side-by-side view"]';
const SHOW_INLINE = 'button[aria-label="Inline view"]';
const MORE = 'button[aria-label="More view options"]';
const CLOSE_DIFF = 'button[aria-label="Close diff"]';
const CONTEXT_LINE = ".diff-line-context .diff-line-content";
const DIFF_PATH = '[data-testid="diff-path"]';
const LOAD_ERROR = '[data-testid="diff-retry"]';
const RENDERED_VIEW = ".rendered-diff";
const COMMENT_ROW = ".comment-row";
const HUNK_HEADER = ".hunk-toolbar";
const DIFF_LINE = ".diff-line";
const METRICS_PROBE = ".metrics-probe";
const ADDED_BLOCK = ".rendered-diff .md-added";
const REMOVED_BLOCK = ".rendered-diff .md-removed";
const IMAGE_SIDE = "figure";
const BINARY_ROW = ".binary-row";

export class DiffPaneDriver {
	constructor(private readonly menu: FakeMenu) {}

	markedLine(): string | null {
		return (
			document
				.querySelector("mark[data-diff-match]")
				?.closest("[data-code-line]")
				?.textContent?.trimEnd() ?? null
		);
	}

	wrapsLine(text: string): boolean {
		return Array.from(
			document.querySelectorAll(".diff-line-content.whitespace-pre-wrap"),
		).some((line) => shownText(line) === text);
	}

	contextLines(): string[] {
		return textsOf(CONTEXT_LINE);
	}

	selectedPath(): string | null {
		return document.querySelector<HTMLElement>(DIFF_PATH)?.dataset.path ?? null;
	}

	disabledActionReasons(): string[] {
		const toolbar = document.querySelector(DIFF_PATH)?.closest(".toolbar");
		return Array.from(
			toolbar?.querySelectorAll<HTMLButtonElement>(
				'button:disabled[data-tooltip], button[aria-disabled="true"][aria-describedby]',
			) ?? [],
			(button) => {
				const description = button.getAttribute("aria-describedby");
				return description
					? (document.getElementById(description)?.textContent?.trim() ?? "")
					: (button.dataset.tooltip ?? "");
			},
		);
	}

	showsLoadError(): boolean {
		return document.querySelector(LOAD_ERROR) !== null;
	}

	rendersMarkdown(): boolean {
		return document.querySelector(RENDERED_VIEW) !== null;
	}

	async retry(): Promise<void> {
		const button = await waitFor("the pane's retry control", () =>
			document.querySelector<HTMLButtonElement>(LOAD_ERROR),
		);

		button.click();
	}

	async showRendered(): Promise<void> {
		const button = await waitFor("the rendered-markdown toggle", () =>
			document.querySelector<HTMLButtonElement>(SHOW_RENDERED),
		);

		button.click();
	}

	async showSource(): Promise<void> {
		const button = await waitFor("the Markdown source toggle", () =>
			document.querySelector<HTMLButtonElement>(SHOW_SOURCE),
		);

		button.click();
	}

	async showFullFile(): Promise<void> {
		await waitFor("the diff source view", () =>
			document.querySelector<HTMLElement>(
				".hunk-view, .split-view, .full-file, .rendered-diff",
			),
		);
		const button = await waitFor("the full-file mode control", () =>
			document.querySelector<HTMLButtonElement>(
				`${SHOW_FULL_FILE}, ${SHOW_HUNKS}`,
			),
		);

		if (button.matches(SHOW_FULL_FILE)) button.click();

		await waitFor("the full-file mode to render", () =>
			document.querySelector<HTMLButtonElement>(SHOW_HUNKS),
		);
	}

	isInHunkMode(): boolean {
		return document.querySelector(SHOW_FULL_FILE) !== null;
	}

	rowsFromTop(): ("comment" | "hunk" | "line")[] {
		const rows = document.querySelectorAll<HTMLElement>(
			`.hunk-view :is(${COMMENT_ROW}, ${HUNK_HEADER}, ${DIFF_LINE})`,
		);

		return Array.from(rows)
			.filter((row) => !row.closest(METRICS_PROBE))
			.map((row) => {
				if (row.matches(COMMENT_ROW)) return "comment";

				if (row.matches(HUNK_HEADER)) return "hunk";

				return "line";
			});
	}

	commentRows(): string[] {
		const rows = document.querySelectorAll<HTMLElement>(
			`:is(.hunk-view, .split-view, .full-file) ${COMMENT_ROW}`,
		);

		return Array.from(rows)
			.filter((row) => !row.closest(METRICS_PROBE))
			.map((row) => row.textContent ?? "");
	}

	async showSideBySide(): Promise<void> {
		const button = await waitFor("the layout toggle", () =>
			document.querySelector<HTMLButtonElement>(
				`${SHOW_SIDE_BY_SIDE}, ${SHOW_INLINE}`,
			),
		);

		if (button.matches(SHOW_SIDE_BY_SIDE)) button.click();

		await waitFor("the layout toggle to offer Inline view", () =>
			document.querySelector<HTMLButtonElement>(SHOW_INLINE),
		);
	}

	async close(): Promise<void> {
		const button = await waitFor("the close-diff control", () =>
			document.querySelector<HTMLButtonElement>(CLOSE_DIFF),
		);
		button.click();
		await waitFor("the diff pane to close", () =>
			document.querySelector(CLOSE_DIFF) ? null : true,
		);
	}

	async escape(): Promise<void> {
		await waitFor("the close-diff control", () =>
			document.querySelector(CLOSE_DIFF),
		);
		if (document.activeElement instanceof HTMLElement) {
			document.activeElement.blur();
		}

		document.body.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Escape",
				bubbles: true,
				cancelable: true,
			}),
		);
		await waitFor("the diff pane to close", () =>
			document.querySelector(CLOSE_DIFF) ? null : true,
		);
	}

	/** The ancestors of the first element matching `selector` that declare a
	 *  vertical scroll container, outermost last. A diff view must have exactly
	 *  one above its content: two give the wheel two places to go on one axis,
	 *  and the inner one, once at its end, chains into the outer and slides the
	 *  pane out of the window. An element that sets only
	 *  `overflow-x` is a vertical scroll container too in a real engine, but
	 *  jsdom does not apply that rule, so this reads only declared vertical
	 *  overflow. */
	verticalScrollersAbove(selector: string): string[] {
		const start = document.querySelector(selector);
		if (!start) throw new Error(`no element matches ${selector}`);

		const scrolls = (value: string) => value === "auto" || value === "scroll";
		const found: string[] = [];
		for (let el = start.parentElement; el; el = el.parentElement) {
			const style = getComputedStyle(el);
			const vertical = style.overflowY;
			const shorthand = style.overflow;
			if (
				scrolls(vertical) ||
				((vertical === "" || vertical === "visible") && scrolls(shorthand))
			) {
				found.push(describe(el));
			}
		}
		return found;
	}

	async toggleIgnoreWhitespace(): Promise<void> {
		const more = await waitFor("the More view options button", () =>
			document.querySelector<HTMLButtonElement>(MORE),
		);

		more.click();
		await waitFor("the More menu", () =>
			this.menu.items().length > 0 ? true : null,
		);
		this.menu.choose("Ignore whitespace changes");
	}

	async showWhitespaceChanges(): Promise<void> {
		const button = await waitFor(
			"the offer to show whitespace changes",
			() =>
				Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
					(candidate) =>
						candidate.textContent?.trim() === "Show whitespace changes",
				) ?? null,
		);

		button.click();
	}

	async renderedBlockMenu(text: string): Promise<void> {
		const block = await waitFor(
			`the rendered block ${text}`,
			() =>
				Array.from(
					document.querySelectorAll<HTMLElement>(
						".rendered-diff .rendered-block",
					),
				).find((candidate) => candidate.textContent?.trim() === text) ?? null,
		);

		await openContextMenu(block, this.menu, text);
	}

	renderedAdded(): string[] {
		return textsOf(ADDED_BLOCK);
	}

	renderedRemoved(): string[] {
		return textsOf(REMOVED_BLOCK);
	}

	renderedUnchanged(): string[] {
		const blocks = document.querySelectorAll<HTMLElement>(
			".rendered-diff .rendered-block:not(.md-added):not(.md-removed)",
		);

		return Array.from(blocks)
			.filter((block) => !block.querySelector(".md-word-delete, .md-word-add"))
			.map((block) => (block.textContent ?? "").trim());
	}

	renderedWordDeleted(): string[] {
		return textsOf(".rendered-diff del.md-word-delete");
	}

	renderedWordAdded(): string[] {
		return textsOf(".rendered-diff ins.md-word-add");
	}

	renderedColumnMarks(side: "before" | "after"): string[] {
		const cell = `.rendered-diff .split-cell[data-side="${
			side === "before" ? "left" : "right"
		}"]`;

		return textsOf(`${cell} del.md-word-delete, ${cell} ins.md-word-add`);
	}

	renderedListItems(): string[] {
		return textsOf(".rendered-diff li:not(.rendered-fold-note)");
	}

	renderedFoldNotes(): string[] {
		return textsOf(".rendered-diff .rendered-fold-note");
	}

	renderedFoldNoteElements(): HTMLElement[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>(
				".rendered-diff .rendered-fold-note",
			),
		);
	}

	renderedBlockNotes(): string[] {
		return textsOf(".rendered-diff .rendered-fold");
	}

	renderedWashed(): Element[] {
		return Array.from(
			document.querySelectorAll(
				".rendered-diff .md-removed:not(.no-wash), .rendered-diff .md-added:not(.no-wash)",
			),
		);
	}

	renderedTintedItems(): { text: string; outermost: boolean }[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>(
				".rendered-diff li.md-added, .rendered-diff li.md-removed",
			),
		).map((li) => ({
			text: li.textContent?.trim() ?? "",
			outermost: Boolean(
				li.parentElement?.parentElement?.classList.contains("markdown-body"),
			),
		}));
	}

	imageSides(): { caption: string; src: string }[] {
		return Array.from(document.querySelectorAll<HTMLElement>(IMAGE_SIDE)).map(
			(side) => ({
				caption: textOf(side.querySelector("figcaption")),
				src: side.querySelector("img")?.getAttribute("src") ?? "",
			}),
		);
	}

	renderedImages(): string[] {
		const images = document.querySelectorAll(`${RENDERED_VIEW} img`);

		return Array.from(images).map((image) => image.getAttribute("src") ?? "");
	}

	binaryNotices(): string[] {
		return textsOf(BINARY_ROW);
	}
}

function shownText(cell: Element): string {
	const text = cell.textContent ?? "";
	const mark = cell.querySelector(".line-end")?.textContent ?? "";
	return text.slice(0, text.length - mark.length);
}

function textsOf(selector: string): string[] {
	const blocks = document.querySelectorAll<HTMLElement>(selector);

	return Array.from(blocks).map((block) => block.textContent?.trim() ?? "");
}

function describe(el: Element): string {
	const classes = Array.from(el.classList).filter(
		(c) => !c.startsWith("svelte-"),
	);
	return classes.length > 0
		? `${el.tagName.toLowerCase()}.${classes.join(".")}`
		: el.tagName.toLowerCase();
}
