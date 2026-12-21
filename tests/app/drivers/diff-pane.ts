import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { openContextMenu } from "./dom.js";

const SHOW_RENDERED = 'button[title="Show rendered markdown"]';
const SHOW_SOURCE = 'button[title="Show source"]';
const SHOW_FULL_FILE = 'button[title="Show full file"]';
const SHOW_HUNKS = 'button[title="Show hunks"]';
const SHOW_SIDE_BY_SIDE = 'button[title="Side-by-side view"]';
const SHOW_INLINE = 'button[title="Inline view"]';
const MORE = 'button[aria-label="More view options"]';
const CLOSE_DIFF = 'button[aria-label="Close diff"]';
const CONTEXT_LINE = ".diff-line-context .diff-line-content";
const DIFF_PATH = '[data-testid="diff-path"]';
const LOAD_ERROR = '[data-testid="diff-retry"]';
const RENDERED_VIEW = ".rendered-diff";
const COMMENT_ROW = ".inline-comment-row";
const SPLIT_COMMENT_ROW = ".split-comment-row";
const FULL_FILE_COMMENT_ROW = ".comment-row";
const HUNK_HEADER = ".hunk-toolbar";
const DIFF_LINE = ".diff-line";
const METRICS_PROBE = ".metrics-probe";
const ADDED_BLOCK = ".rendered-diff .md-added";
const REMOVED_BLOCK = ".rendered-diff .md-removed";
const IMAGE_SIDE = "figure";
const BINARY_ROW = ".binary-row";

/** The center diff pane's markdown affordance: the source/rendered toggle and
 *  the tinted blocks the rendered view shows. */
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
		return [
			...document.querySelectorAll(
				".diff-line.whitespace-pre-wrap .diff-line-content",
			),
		].some((line) => shownText(line) === text);
	}

	/** The content of every unchanged row in the pane, topmost first. A
	 *  current-file view is all context, so this is how a test reads it. */
	contextLines(): string[] {
		return textsOf(CONTEXT_LINE);
	}

	/** The path the pane's header says it is showing, which is what a refresh in
	 *  place must leave alone. */
	selectedPath(): string | null {
		return document.querySelector<HTMLElement>(DIFF_PATH)?.dataset.path ?? null;
	}

	disabledActionReasons(): string[] {
		const toolbar = document.querySelector(DIFF_PATH)?.closest(".toolbar");
		return Array.from(
			toolbar?.querySelectorAll<HTMLButtonElement>(
				'button:disabled[title], button[aria-disabled="true"][aria-describedby]',
			) ?? [],
			(button) => {
				const description = button.getAttribute("aria-describedby");
				return description
					? (document.getElementById(description)?.textContent?.trim() ?? "")
					: button.title;
			},
		);
	}

	/** Whether the pane is showing a failed read rather than content, which is
	 *  the presentation that carries the Retry. */
	showsLoadError(): boolean {
		return document.querySelector(LOAD_ERROR) !== null;
	}

	/** Whether the pane is rendering markdown rather than source. The rendered
	 *  view outranks the failed-read presentation, so it stays up on whatever
	 *  payload the pane still holds. */
	rendersMarkdown(): boolean {
		return document.querySelector(RENDERED_VIEW) !== null;
	}

	/** Re-asks for the content the pane failed to load. */
	async retry(): Promise<void> {
		const button = await waitFor("the pane's retry control", () =>
			document.querySelector<HTMLButtonElement>(LOAD_ERROR),
		);

		button.click();
	}

	/** Switches the pane from source to rendered markdown. */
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

	/** Switches the pane from hunk mode to the whole file. */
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

	/** Whether the pane remains in hunk mode. */
	isInHunkMode(): boolean {
		return document.querySelector(SHOW_FULL_FILE) !== null;
	}

	/** What the hunk view shows, topmost first, as a comment row, a hunk header
	 *  or a line. The font metrics probe is excluded. */
	rowsFromTop(): ("comment" | "hunk" | "line")[] {
		const rows = document.querySelectorAll<HTMLElement>(
			`.hunk-view :is(${COMMENT_ROW}, ${HUNK_HEADER}, ${DIFF_LINE})`,
		);

		return [...rows]
			.filter((row) => !row.closest(METRICS_PROBE))
			.map((row) => {
				if (row.matches(COMMENT_ROW)) return "comment";
				if (row.matches(HUNK_HEADER)) return "hunk";
				return "line";
			});
	}

	/** The text of each comment row any diff view shows, hunk, side-by-side or
	 *  full file, topmost first. The off-screen probes that measure rows are
	 *  not shown. */
	commentRows(): string[] {
		const rows = document.querySelectorAll<HTMLElement>(
			`.hunk-view ${COMMENT_ROW}, .split-view ${SPLIT_COMMENT_ROW}, .full-file ${FULL_FILE_COMMENT_ROW}`,
		);

		return [...rows]
			.filter((row) => !row.closest(METRICS_PROBE))
			.map((row) => row.textContent ?? "");
	}

	/** Switches the pane from inline to side-by-side, if it is not there already. */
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

	/** Closes the center diff and returns to the graph/detail layout. */
	async close(): Promise<void> {
		const button = await waitFor("the close-diff control", () =>
			document.querySelector<HTMLButtonElement>(CLOSE_DIFF),
		);
		button.click();
		await waitFor("the diff pane to close", () =>
			document.querySelector(CLOSE_DIFF) ? null : true,
		);
	}

	/** Presses Escape with the focus on no control, as after a press on the
	 *  code, and waits until the diff closes. */
	async escape(): Promise<void> {
		await waitFor("the close-diff control", () =>
			document.querySelector(CLOSE_DIFF),
		);
		if (document.activeElement instanceof HTMLElement)
			document.activeElement.blur();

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
	 *  pane out of the window (TRUNK-127). An element that sets only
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

	/** Flips the ignore-whitespace toggle. The view then hides whitespace-only
	 *  hunks, which is what makes a hunk's position in the view differ from its
	 *  position in a diff built without the option. */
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

	/** Takes the way out an empty file offers when ignoring whitespace hid
	 *  every change it had, which waits for that offer to appear. */
	async showWhitespaceChanges(): Promise<void> {
		const button = await waitFor(
			"the offer to show whitespace changes",
			() =>
				[...document.querySelectorAll<HTMLButtonElement>("button")].find(
					(candidate) =>
						candidate.textContent?.trim() === "Show whitespace changes",
				) ?? null,
		);

		button.click();
	}

	/** Right-clicks the rendered block that reads `text`, returning once the
	 *  menu it opens is on screen. */
	async renderedBlockMenu(text: string): Promise<void> {
		const block = await waitFor(
			`the rendered block ${text}`,
			() =>
				[
					...document.querySelectorAll<HTMLElement>(
						".rendered-diff .rendered-block",
					),
				].find((candidate) => candidate.textContent?.trim() === text) ?? null,
		);

		await openContextMenu(block, this.menu, text);
	}

	/** The text of every green (added) rendered block, topmost first. */
	renderedAdded(): string[] {
		return textsOf(ADDED_BLOCK);
	}

	/** The text of every red (removed) rendered block, topmost first. */
	renderedRemoved(): string[] {
		return textsOf(REMOVED_BLOCK);
	}

	/** The text of every rendered block showing no change at all, topmost
	 *  first: no tint on the block and no word mark inside it. This is the
	 *  context around a change, which a renamed file must keep. */
	renderedUnchanged(): string[] {
		const blocks = document.querySelectorAll<HTMLElement>(
			".rendered-diff .rendered-block:not(.md-added):not(.md-removed)",
		);

		return [...blocks]
			.filter((block) => !block.querySelector(".md-word-delete, .md-word-add"))
			.map((block) => (block.textContent ?? "").trim());
	}

	/** The text of every del word mark in the rendered view, topmost first. */
	renderedWordDeleted(): string[] {
		return textsOf(".rendered-diff del.md-word-delete");
	}

	/** The text of every ins word mark in the rendered view, topmost first. */
	renderedWordAdded(): string[] {
		return textsOf(".rendered-diff ins.md-word-add");
	}

	/** The text of every word mark in one side-by-side column, topmost first:
	 *  what left, read off the before column, or what arrived, read off the
	 *  after one. Inline has one stream and no columns, so this is empty there. */
	renderedColumnMarks(side: "before" | "after"): string[] {
		const cell = `.rendered-diff .split-cell[data-side="${
			side === "before" ? "left" : "right"
		}"]`;

		return textsOf(`${cell} del.md-word-delete, ${cell} ins.md-word-add`);
	}

	/** The text of every list item the rendered view shows, topmost first. A
	 *  fold's own gap-note element (`renderedFoldNotes`) is not an item and is
	 *  excluded, even though it renders as an `<li>` too. */
	renderedListItems(): string[] {
		return textsOf(".rendered-diff li:not(.rendered-fold-note)");
	}

	/** The container fold's "N items hidden" notes, one per gap the fold left,
	 *  topmost first. Each is a real element the backend spliced into the
	 *  folded fragment, not a document-level note. */
	renderedFoldNotes(): string[] {
		return textsOf(".rendered-diff .rendered-fold-note");
	}

	/** The fold-note elements themselves, topmost first, for checks on how
	 *  they render rather than what they say: a list note must draw no bullet,
	 *  a table note's cell must span the row. */
	renderedFoldNoteElements(): HTMLElement[] {
		return [
			...document.querySelectorAll<HTMLElement>(
				".rendered-diff .rendered-fold-note",
			),
		];
	}

	/** The reflow/reasoning note the frontend draws under a block whose two
	 *  sides render the same visible text ("Reflowed but renders identically"). */
	renderedBlockNotes(): string[] {
		return textsOf(".rendered-diff .rendered-fold");
	}

	/** The rendered blocks still carrying the full background wash. */
	renderedWashed(): Element[] {
		return [
			...document.querySelectorAll(
				".rendered-diff .md-removed:not(.no-wash), .rendered-diff .md-added:not(.no-wash)",
			),
		];
	}

	/** Every tinted list item, as its text and whether it is a direct child of
	 *  the block's outermost list — which is what decides whether its highlight
	 *  bleeds across the prose inset to the pane edge or stops at its own
	 *  bullet. jsdom lays nothing out, so this reports the structure the CSS
	 *  keys on, not the painted geometry. */
	renderedTintedItems(): { text: string; outermost: boolean }[] {
		return [
			...document.querySelectorAll<HTMLElement>(
				".rendered-diff li.md-added, .rendered-diff li.md-removed",
			),
		].map((li) => ({
			text: li.textContent?.trim() ?? "",
			outermost: Boolean(
				li.parentElement?.parentElement?.classList.contains("markdown-body"),
			),
		}));
	}

	/** Each side an image diff shows, left to right: its caption as one line and
	 *  the address the picture is read from. */
	imageSides(): { caption: string; src: string }[] {
		return [...document.querySelectorAll<HTMLElement>(IMAGE_SIDE)].map(
			(side) => ({
				caption: (side.querySelector("figcaption")?.textContent ?? "")
					.replace(/\s+/g, " ")
					.trim(),
				src: side.querySelector("img")?.getAttribute("src") ?? "",
			}),
		);
	}

	/** The address of each image the rendered view shows, topmost first. */
	renderedImages(): string[] {
		const images = document.querySelectorAll(`${RENDERED_VIEW} img`);

		return [...images].map((image) => image.getAttribute("src") ?? "");
	}

	/** What the pane says in place of a binary file's lines. */
	binaryNotices(): string[] {
		return textsOf(BINARY_ROW);
	}
}

/** The text a code cell shows, without the mark that draws its line break. */
function shownText(cell: Element): string {
	const text = cell.textContent ?? "";
	const mark = cell.querySelector(".line-end")?.textContent ?? "";
	return text.slice(0, text.length - mark.length);
}

function textsOf(selector: string): string[] {
	const blocks = document.querySelectorAll<HTMLElement>(selector);

	return [...blocks].map((block) => block.textContent?.trim() ?? "");
}

/** A tag and its classes with the Svelte scope hash removed, so an assertion
 *  failure names the element as its component does. */
function describe(el: Element): string {
	const classes = [...el.classList].filter((c) => !c.startsWith("svelte-"));
	return classes.length > 0
		? `${el.tagName.toLowerCase()}.${classes.join(".")}`
		: el.tagName.toLowerCase();
}
