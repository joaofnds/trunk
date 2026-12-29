import { waitFor } from "../harness/wait.js";
import { firstMatching, typeInto } from "./dom.js";

const INPUT = "search input";
const COUNT = /^(\d+ of \d+|0 matches)$/;

export class SearchDriver {
	async query(text: string): Promise<void> {
		const input = await waitFor("the search input", () =>
			document.querySelector<HTMLInputElement>(`${INPUT}:focus`),
		);

		typeInto(input, text);
	}

	async escapeFromNavigation(): Promise<void> {
		const button = await waitFor("the current finder's next button", () =>
			document.activeElement
				?.closest("search")
				?.querySelector<HTMLButtonElement>('[aria-label="Next match"]'),
		);
		button.focus();
		button.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Escape",
				bubbles: true,
				cancelable: true,
			}),
		);
	}

	nextMatch(): Promise<void> {
		return this.pressEnter({ shiftKey: false });
	}

	previousMatch(): Promise<void> {
		return this.pressEnter({ shiftKey: true });
	}

	private async pressEnter({
		shiftKey,
	}: Pick<KeyboardEvent, "shiftKey">): Promise<void> {
		const input = await waitFor("the focused search input", () =>
			document.querySelector<HTMLInputElement>(`${INPUT}:focus`),
		);
		input.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Enter",
				shiftKey,
				bubbles: true,
				cancelable: true,
			}),
		);
	}

	isOpen(): boolean {
		return document.querySelector(INPUT) !== null;
	}

	matchCount(): string | null {
		return (
			firstMatching("span", (text) => COUNT.test(text))?.textContent?.trim() ??
			null
		);
	}
}
