import {
	COMMENT_ROW,
	CONTEXT_LINE,
	DIFF_LINE,
	ENDING_NOTE,
	FILE_NOTICE,
	HUNK_HEADER,
	LINE_CODE,
	RENDERED_BLOCK,
	RENDERED_DIFF,
} from "../../../src/__tests__/helpers/diff-parts.js";
import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import { itemAt } from "../../../src/lib/item-at.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { openContextMenu } from "./dom.js";
import { verticalScrollersAround } from "./vertical-scrollers.js";

const SHOW_RENDERED = 'button[aria-label="Show rendered markdown"]';
const SHOW_SOURCE = 'button[aria-label="Show source"]';
const SHOW_FULL_FILE = 'button[aria-label="Show full file"]';
const SHOW_HUNKS = 'button[aria-label="Show hunks"]';
const SHOW_SIDE_BY_SIDE = 'button[aria-label="Side-by-side view"]';
const SHOW_INLINE = 'button[aria-label="Inline view"]';
const MORE = 'button[aria-label="More view options"]';
const CLOSE_DIFF = 'button[aria-label="Close diff"]';
const DIFF_PATH = '[data-testid="diff-path"]';
const LOAD_ERROR = '[data-testid="diff-retry"]';
const ADDED_BLOCK = `${RENDERED_DIFF} .md-added`;
const REMOVED_BLOCK = `${RENDERED_DIFF} .md-removed`;
const IMAGE_SIDE = "figure";
const HIDDEN_WHITESPACE = '[data-testid="hidden-whitespace"] span:last-of-type';
const SHOW_WHITESPACE = "Show Whitespace Changes";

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

	scrollToTop(): void {
		const line = document.querySelector("[data-code-line]");
		if (!line) throw new Error("the diff shows no line");

		const viewport = itemAt(verticalScrollersAround(line), 0);
		viewport.scrollTop = 0;
		viewport.dispatchEvent(new Event("scroll"));
	}

	wrapsLine(text: string): boolean {
		return Array.from(
			document.querySelectorAll(`${LINE_CODE}.whitespace-pre-wrap`),
		).some((line) => shownText(line) === text);
	}

	endingNotes(): { line: string; note: string }[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>(ENDING_NOTE),
			(note) => ({
				line: textOf(note.closest(LINE_CODE)),
				note: note.dataset.endingNote ?? "",
			}),
		);
	}

	contextLines(): string[] {
		return textsOf(`${CONTEXT_LINE} ${LINE_CODE}`);
	}

	selectedPath(): string | null {
		return document.querySelector<HTMLElement>(DIFF_PATH)?.dataset.path ?? null;
	}

	disabledActionReasons(): string[] {
		const toolbar = document
			.querySelector(DIFF_PATH)
			?.closest('[data-testid="diff-toolbar"]');
		return Array.from(
			toolbar?.querySelectorAll<HTMLButtonElement>(
				'button[aria-disabled="true"][aria-describedby]',
			) ?? [],
			(button) => button.dataset.tooltip ?? "",
		);
	}

	showsLoadError(): boolean {
		return document.querySelector(LOAD_ERROR) !== null;
	}

	rendersMarkdown(): boolean {
		return document.querySelector(RENDERED_DIFF) !== null;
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
			document.querySelector<HTMLElement>(`[data-pane], ${RENDERED_DIFF}`),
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
			`[data-pane="hunk"] :is(${COMMENT_ROW}, ${HUNK_HEADER}, ${DIFF_LINE})`,
		);

		return Array.from(rows).map((row) => {
			if (row.matches(COMMENT_ROW)) return "comment";

			if (row.matches(HUNK_HEADER)) return "hunk";

			return "line";
		});
	}

	commentRows(): string[] {
		const rows = document.querySelectorAll<HTMLElement>(
			`[data-pane] ${COMMENT_ROW}`,
		);

		return Array.from(rows).map((row) => row.textContent ?? "");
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
		await waitFor(
			"the diff pane to close",
			() => !document.querySelector(CLOSE_DIFF),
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
		await waitFor(
			"the diff pane to close",
			() => !document.querySelector(CLOSE_DIFF),
		);
	}

	/** A diff view must have exactly one vertical scroll container above its
	 *  content: with two, the inner one, once at its end, chains into the outer
	 *  and slides the pane out of the window. jsdom does not make an element that
	 *  sets only `overflow-x` a vertical container, so this reads declared
	 *  vertical overflow alone. */
	verticalScrollersAbove(selector: string): string[] {
		const start = document.querySelector(selector);
		if (!start) throw new Error(`no element matches ${selector}`);

		return verticalScrollersAround(start).map(describe);
	}

	async toggleIgnoreWhitespace(): Promise<void> {
		const more = await waitFor("the More view options button", () =>
			document.querySelector<HTMLButtonElement>(MORE),
		);

		more.click();
		await waitFor("the More menu", () => this.menu.items().length > 0);
		this.menu.choose("Ignore Whitespace Changes");
	}

	hiddenWhitespace(): string | null {
		return document.querySelector(HIDDEN_WHITESPACE)?.textContent ?? null;
	}

	async showWhitespaceChanges(): Promise<void> {
		const button = await waitFor("the offer to show whitespace changes", () =>
			Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
				(candidate) =>
					(candidate.ariaLabel ?? candidate.textContent.trim()) ===
					SHOW_WHITESPACE,
			),
		);

		button.click();
	}

	async renderedBlockMenu(text: string): Promise<void> {
		const block = await waitFor(`the rendered block ${text}`, () =>
			Array.from(
				document.querySelectorAll<HTMLElement>(
					`${RENDERED_DIFF} ${RENDERED_BLOCK}`,
				),
			).find((candidate) => candidate.textContent?.trim() === text),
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
			`${RENDERED_DIFF} ${RENDERED_BLOCK}:not(.md-added):not(.md-removed)`,
		);

		return Array.from(blocks)
			.filter((block) => !block.querySelector(".md-word-delete, .md-word-add"))
			.map((block) => (block.textContent ?? "").trim());
	}

	renderedWordDeleted(): string[] {
		return textsOf(`${RENDERED_DIFF} del.md-word-delete`);
	}

	renderedWordAdded(): string[] {
		return textsOf(`${RENDERED_DIFF} ins.md-word-add`);
	}

	renderedColumnMarks(side: "before" | "after"): string[] {
		const cell = `${RENDERED_DIFF} [data-side="${
			side === "before" ? "old" : "new"
		}"]`;

		return textsOf(`${cell} del.md-word-delete, ${cell} ins.md-word-add`);
	}

	renderedListItems(): string[] {
		return textsOf(`${RENDERED_DIFF} li:not(.rendered-fold-note)`);
	}

	renderedColumns(): string[] {
		return textsOf(`${RENDERED_DIFF} th`);
	}

	renderedFoldNotes(): string[] {
		return textsOf(`${RENDERED_DIFF} .rendered-fold-note`);
	}

	renderedFoldNoteElements(): HTMLElement[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>(
				`${RENDERED_DIFF} .rendered-fold-note`,
			),
		);
	}

	renderedBlockNotes(): string[] {
		return textsOf(`${RENDERED_DIFF} [data-testid="block-note"]`);
	}

	renderedWashed(): Element[] {
		return Array.from(
			document.querySelectorAll(
				`${RENDERED_DIFF} :is(.md-removed, .md-added):not([data-wash="none"])`,
			),
		);
	}

	renderedTintedItems(): { text: string; outermost: boolean }[] {
		return Array.from(
			document.querySelectorAll<HTMLElement>(
				`${RENDERED_DIFF} li.md-added, ${RENDERED_DIFF} li.md-removed`,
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
		const images = document.querySelectorAll(`${RENDERED_DIFF} img`);

		return Array.from(images).map((image) => image.getAttribute("src") ?? "");
	}

	fileNotice(): { title: string; text: string } | null {
		const notice = document.querySelector(FILE_NOTICE);
		if (notice === null) return null;

		return {
			title: textOf(notice.querySelector("h3")),
			text: textOf(notice.querySelector("p")),
		};
	}
}

function shownText(cell: Element): string {
	const text = cell.textContent ?? "";
	const mark = cell.querySelector("[data-line-end]")?.textContent ?? "";

	return text.slice(0, text.length - mark.length);
}

function textsOf(selector: string): string[] {
	const blocks = document.querySelectorAll<HTMLElement>(selector);

	return Array.from(blocks).map((block) => block.textContent?.trim() ?? "");
}

function describe(element: Element): string {
	const classes = Array.from(element.classList).filter(
		(c) => !c.startsWith("svelte-"),
	);
	return classes.length > 0
		? `${element.tagName.toLowerCase()}.${classes.join(".")}`
		: element.tagName.toLowerCase();
}
