import { waitFor } from "../harness/wait.js";
import {
	enabledButton,
	enabledControl,
	enabledIn,
	textIn,
	textOf,
	visible,
	visibleElement,
	writeVisible,
} from "./dom.js";

const HUNK_TOOLBAR = ".hunk-toolbar";
const COMMENT = "Comment";
const COMMENT_FILE = 'button[aria-label="Comment File"]';
const COMPOSER_TEXT = '.comment-composer textarea[aria-label="Comment"]';
const SUBMIT = '[data-testid="comment-submit"]';
const HOLD = "Start a batch";
const SELECTABLE_LINE = "[data-gutter-grip]";

/**
 * A new comment, from the lines it is about to the press that sends it. Every
 * gesture waits for its control to be enabled before clicking, since jsdom
 * dispatches no click on a disabled button and Submit is disabled until the
 * composer holds text.
 */
export class CommentComposerDriver {
	/** Comments the hunk at `ordinal`, topmost first. With no line selection this
	 *  is the whole-hunk affordance. */
	async commentOnHunk(ordinal: number): Promise<void> {
		const button = await waitFor(`${COMMENT} on hunk ${ordinal}`, () =>
			enabledIn(toolbars()[ordinal], COMMENT),
		);

		button.click();
	}

	/** Comments the entire file from the diff toolbar. */
	async commentOnFile(): Promise<void> {
		const button = await waitFor("the Comment File affordance", () =>
			enabledControl(COMMENT_FILE),
		);

		button.click();
	}

	/** Clicks the gutter of the 1-based `lineno`-th selectable line in the pane,
	 *  which is the gesture that arms the full-file Comment affordance. */
	async selectLine(lineno: number): Promise<void> {
		const gutter = await waitFor(`line ${lineno} in the pane`, () => {
			const lines = Array.from(
				document.querySelectorAll<HTMLElement>(SELECTABLE_LINE),
			);
			return lines[lineno - 1] ?? null;
		});

		pressGutter(gutter);
	}

	/** Selects the visible new-side gutter whose displayed line number matches. */
	async selectNewLine(lineno: number): Promise<void> {
		const gutter = await waitFor(
			`new line ${lineno} in the pane`,
			() =>
				Array.from(
					document.querySelectorAll<HTMLElement>(SELECTABLE_LINE),
				).find(
					(line) =>
						line
							.querySelectorAll<HTMLElement>(".gutter-num")[1]
							?.textContent?.trim() === String(lineno),
				) ?? null,
		);

		pressGutter(gutter);
	}

	/** Presses the Comment affordance the line selection arms. */
	async commentOnSelection(): Promise<void> {
		const button = await waitFor("the full-file Comment affordance", () => {
			const action = selectionCommentButton();
			return action?.disabled === false ? action : null;
		});

		button.click();
	}

	/** Whether the current full-file line selection has armed its Comment action. */
	canCommentOnSelection(): boolean {
		return selectionCommentButton()?.disabled === false;
	}

	/** Whether the full-file Comment action is visible, including when disabled. */
	showsCommentOnSelection(): boolean {
		return selectionCommentButton() !== null;
	}

	/** Types into the open composer. */
	async write(text: string): Promise<void> {
		await writeVisible(COMPOSER_TEXT, text, "the open composer");
	}

	/** The visible composer's unsent text and captured line range. A comment on
	 *  the whole file names the file and keeps its lines in the heading's title. */
	draft(): { text: string; range: string } | null {
		const field = visibleElement<HTMLTextAreaElement>(COMPOSER_TEXT);
		const composer = field?.closest<HTMLElement>(".comment-composer");
		const lines = composer?.querySelector<HTMLElement>(
			".composer-preview [title]",
		)?.title;
		return field && composer
			? {
					text: field.value,
					range: lines ?? textIn(composer, ".composer-preview"),
				}
			: null;
	}

	showsRangeExtensionHint(): boolean {
		return (
			document
				.querySelector(".comment-composer .comment-editor-hint")
				?.textContent?.includes("click a line number to extend") ?? false
		);
	}

	inSourceRow(): boolean {
		return document.querySelector(".composer-row .comment-composer") !== null;
	}

	/** Where the visible composer says its comment will land. */
	landing(): string | null {
		const composer = visibleElement<HTMLElement>(".comment-composer");
		return composer ? textIn(composer, ".composer-landing") : null;
	}

	/** Submits the composer, which is what sends the comment. */
	async submit(): Promise<void> {
		const button = await waitFor("an enabled submit button", () =>
			enabledControl(SUBMIT),
		);

		button.click();
	}

	/** Holds the composer's comment in a new batch instead of sending it. */
	async holdInBatch(): Promise<void> {
		const button = await waitFor("an enabled hold button", () =>
			enabledButton(HOLD),
		);

		button.click();
	}
}

function toolbars(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>(HUNK_TOOLBAR));
}

function selectionCommentButton(): HTMLButtonElement | null {
	return (
		Array.from(document.querySelectorAll("button")).find(
			(button) =>
				/^Comment on \d+ lines?$/.test(textOf(button)) && visible(button),
		) ?? null
	);
}

function pressGutter(gutter: HTMLElement): void {
	gutter.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
	gutter.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
	gutter.dispatchEvent(new MouseEvent("click", { bubbles: true }));
}
