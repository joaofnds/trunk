import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import { waitFor } from "../harness/wait.js";
import type { AppClock } from "./app-clock.js";

const OPTION = 'dialog[open] [role="option"]';

export class RecentPickerDriver {
	constructor(private readonly clock: AppClock) {}

	async open(): Promise<void> {
		await this.clock.settled();
		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);

		await waitFor("the recent picker", () =>
			document.querySelector("dialog[open]"),
		);
	}

	options(): string[] {
		return Array.from(document.querySelectorAll(OPTION)).map(textOf);
	}

	async choose(words: string): Promise<void> {
		await this.#press(`the option ${words}`, (text) => text.startsWith(words));
	}

	async enterMachine(machine: string): Promise<void> {
		const sharing = `${machine} Sharing`;
		await this.#press(`the option ${sharing}`, (text) => text === sharing);

		await waitFor(`the recent picker in ${machine}`, () =>
			document.querySelector(
				`dialog[open] input[aria-label="Search ${machine}"]`,
			),
		);
	}

	async showHiddenFolders(): Promise<void> {
		const field = await waitFor("the recent picker browsing a Mac", () =>
			document.querySelector<HTMLInputElement>(
				'dialog[open] input[aria-label^="Search folders on"]',
			),
		);

		field.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: ".",
				metaKey: true,
				shiftKey: true,
				bubbles: true,
			}),
		);
	}

	async #press(
		description: string,
		matches: (text: string) => boolean,
	): Promise<void> {
		const option = await this.clock.elapseUntil(
			description,
			() =>
				Array.from(document.querySelectorAll<HTMLElement>(OPTION)).find(
					(shown) => matches(textOf(shown)),
				) ?? null,
		);

		option.click();
	}
}
