import {
	COMPOSER,
	COMPOSER_HEADING,
	COMPOSER_LANDING,
	COMPOSER_ROW,
} from "../../../src/__tests__/helpers/composer-parts.js";
import {
	HUNK_HEADER,
	LINE_NUMBER,
} from "../../../src/__tests__/helpers/diff-parts.js";
import { isEnabled } from "../../../src/drive-gestures.js";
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

const COMMENT = "Comment";
const COMMENT_FILE = 'button[aria-label="Comment File"]';
const COMPOSER_TEXT = `${COMPOSER} textarea[aria-label="Comment"]`;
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
	async commentOnHunk(ordinal: number): Promise<void> {
		const button = await waitFor(`${COMMENT} on hunk ${ordinal}`, () =>
			enabledIn(toolbars()[ordinal], COMMENT),
		);

		button.click();
	}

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

	async selectNewLine(lineno: number): Promise<void> {
		const gutter = await waitFor(
			`new line ${lineno} in the pane`,
			() =>
				Array.from(
					document.querySelectorAll<HTMLElement>(SELECTABLE_LINE),
				).find(
					(line) =>
						line
							.querySelectorAll<HTMLElement>(LINE_NUMBER)[1]
							?.textContent?.trim() === String(lineno),
				) ?? null,
		);

		pressGutter(gutter);
	}

	async commentOnSelection(): Promise<void> {
		const button = await waitFor("the full-file Comment affordance", () => {
			const action = selectionCommentButton();
			return action && isEnabled(action) ? action : null;
		});

		button.click();
	}

	canCommentOnSelection(): boolean {
		const action = selectionCommentButton();

		return action !== null && isEnabled(action);
	}

	showsCommentOnSelection(): boolean {
		return selectionCommentButton() !== null;
	}

	async write(text: string): Promise<void> {
		await writeVisible(COMPOSER_TEXT, text, "the open composer");
	}

	draft(): { text: string; range: string } | null {
		const field = visibleElement<HTMLTextAreaElement>(COMPOSER_TEXT);
		const composer = field?.closest<HTMLElement>(COMPOSER);
		const lines = composer?.querySelector<HTMLElement>(
			`${COMPOSER_HEADING} [data-tooltip]`,
		)?.dataset.tooltip;
		return field && composer
			? {
					text: field.value,
					range: lines ?? textIn(composer, COMPOSER_HEADING),
				}
			: null;
	}

	showsRangeExtensionHint(): boolean {
		return (
			document
				.querySelector(COMPOSER)
				?.textContent?.includes("click a line number to extend") ?? false
		);
	}

	async settleInSourceRow(): Promise<void> {
		await waitFor("the composer in its row of the source", () =>
			document.querySelector(`${COMPOSER_ROW} ${COMPOSER}`),
		);
	}

	landing(): string | null {
		const composer = visibleElement<HTMLElement>(COMPOSER);
		return composer ? textIn(composer, COMPOSER_LANDING) : null;
	}

	async submit(): Promise<void> {
		const button = await waitFor("an enabled submit button", () =>
			enabledControl(SUBMIT),
		);

		button.click();
	}

	async holdInBatch(): Promise<void> {
		const button = await waitFor("an enabled hold button", () =>
			enabledButton(HOLD),
		);

		button.click();
	}
}

function toolbars(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>(HUNK_HEADER));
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
