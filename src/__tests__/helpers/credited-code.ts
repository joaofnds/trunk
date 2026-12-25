import { fireEvent, screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import type { ShownAuthors } from "../../lib/diff/diff-layout.svelte.js";
import type { LineSide } from "../../lib/files/shown-file.js";
import type { LineAuthor } from "../../lib/history/line-author.js";
import { LineCredit } from "../../lib/history/line-credit.svelte.js";
import { COMMIT_SIDES } from "./credited-reader.js";
import { FakeLineAuthors } from "./fake-line-authors.js";
import { repliesShown } from "./replies-shown.js";
import { drawTextAt, forgetTextBoxes } from "./text-layout.js";

export class CreditedCode {
	readonly authors = new FakeLineAuthors();
	readonly opened: LineAuthor[] = [];
	readonly openedBefore: LineAuthor[] = [];
	readonly #credit: LineCredit;

	private constructor(enabled: boolean) {
		this.#credit = new LineCredit({
			authors: this.authors,
			enabled: () => enabled,
			sides: () => COMMIT_SIDES,
			ignoreWhitespace: () => false,
			capacity: 10,
			leaveListsOut: () => {},
		});
	}

	static untilTestEnds(): CreditedCode {
		drawTextAt([]);
		onTestFinished(forgetTextBoxes);
		return new CreditedCode(true);
	}

	static turnedOff(): CreditedCode {
		return new CreditedCode(false);
	}

	get shown(): ShownAuthors {
		return {
			credit: this.#credit,
			blame: null,
			open: (author) => {
				this.opened.push(author);
			},
			openBefore: (author) => {
				this.openedBefore.push(author);
			},
		};
	}

	get line(): { side: LineSide; number: number } | null {
		const chosen = this.#credit.chosenLine;
		return chosen && { side: chosen.side, number: chosen.number };
	}
}

export function creditTo(author: string): HTMLElement | null {
	return screen.queryByRole("button", {
		name: new RegExp(`^Show where this line last changed\\. ${author}`),
	});
}

export async function clickCode(line: HTMLElement): Promise<void> {
	await fireEvent.click(line);
	await repliesShown();
}

export function focusableCode(): HTMLElement | null {
	return screen.queryByRole("textbox", { name: "Code" });
}

/** Presses `key` in the code, and says whether the browser may act on it. */
export async function pressInCode(key: string): Promise<boolean> {
	const code = focusableCode();
	if (!code) throw new Error("the code takes no keys");

	const leftToBrowser = await fireEvent.keyDown(code, { key });
	await repliesShown();
	return leftToBrowser;
}
