import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	enabledButton,
	typeInto,
} from "./dom.js";

const COMMENT_ON_FILE = "Comment on a file…";
const FINDER_INPUT = '[aria-label="Find a tracked file to comment on"]';
const FINDER_LIST = '[aria-label="Tracked files"]';
const FINDER_ROW = `${FINDER_LIST} [role="option"]`;

export class FileFinderDriver {
	async open(): Promise<void> {
		const button = await waitFor("the comment-on-a-file button", () =>
			enabledButton(COMMENT_ON_FILE),
		);

		button.click();
	}

	async find(query: string): Promise<void> {
		const field = await waitFor("the open file finder", () =>
			document.querySelector<HTMLInputElement>(FINDER_INPUT),
		);

		typeInto(field, query);
	}

	rows(): string[] {
		return Array.from(document.querySelectorAll<HTMLElement>(FINDER_ROW)).map(
			(row) => row.getAttribute("aria-label") ?? "",
		);
	}

	isOpen(): boolean {
		return document.querySelector(FINDER_INPUT) !== null;
	}

	scrollTop(): number {
		return document.querySelector(FINDER_LIST)?.scrollTop ?? 0;
	}

	async press(key: "PageDown" | "Enter"): Promise<void> {
		const field = await waitFor("the focused finder field", () =>
			document.querySelector<HTMLInputElement>(`${FINDER_INPUT}:focus`),
		);
		field.dispatchEvent(
			new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
		);
	}

	badge(): CommentBadge | null {
		return commentBadgeIn(document.querySelector(FINDER_LIST));
	}

	async openTopRow(): Promise<void> {
		const row = await waitFor("a finder row", () => {
			const first = document.querySelector<HTMLButtonElement>(FINDER_ROW);
			return first && !first.disabled ? first : null;
		});

		row.click();
	}
}
