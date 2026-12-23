import { fireEvent, screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import type { DiffSides } from "../../lib/diff-sides.js";
import type { LineAuthor } from "../../lib/line-author.js";
import { LineCredit } from "../../lib/line-credit.svelte.js";
import type { LineSide } from "../../lib/shown-file.js";
import { FakeLineAuthors } from "./fake-line-authors.js";
import { repliesShown } from "./replies-shown.js";
import { drawTextAt, forgetTextBoxes } from "./text-layout.js";

export const PARENT = "decade0000000000000000000000000000000000";
export const COMMIT = "c0ffee0000000000000000000000000000000000";
const SIDES: DiffSides = {
	before: { type: "commit", oid: PARENT },
	after: { type: "commit", oid: COMMIT },
};

/** The diff of `COMMIT` with a credit on the reader's line, taken from the
 *  authors a test seeds, and what the reader opened from it. */
export class CreditedCode {
	readonly authors = new FakeLineAuthors();
	readonly opened: LineAuthor[] = [];
	readonly openedBefore: LineAuthor[] = [];
	readonly #credit: LineCredit;

	private constructor(enabled: boolean) {
		this.#credit = new LineCredit({
			authors: this.authors,
			enabled: () => enabled,
			sides: () => SIDES,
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

	/** What a layout is given to show the credit. */
	get props() {
		return {
			credit: this.#credit,
			onopencredit: (author: LineAuthor) => {
				this.opened.push(author);
			},
			onopenbefore: (author: LineAuthor) => {
				this.openedBefore.push(author);
			},
		};
	}

	/** The reader's line, by the side that shows it. */
	get line(): { side: LineSide; number: number } | null {
		const chosen = this.#credit.chosenLine;
		return chosen && { side: chosen.side, number: chosen.number };
	}
}

/** The button that names `author` for one line. */
export function creditTo(author: string): HTMLElement | null {
	return screen.queryByRole("button", {
		name: new RegExp(`^Show where this line last changed\\. ${author}`),
	});
}

/** Clicks a line's own text, as a reader does to ask who wrote it. */
export async function clickCode(line: HTMLElement): Promise<void> {
	await fireEvent.click(line);
	await repliesShown();
}

/** The code as a stop in the Tab order, which it is while the credit is on. */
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
