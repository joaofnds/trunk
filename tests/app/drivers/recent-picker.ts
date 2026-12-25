import { waitFor } from "../harness/wait.js";
import type { AppClock } from "./app-clock.js";
import { textOf } from "./dom.js";

const OPTION = 'dialog[open] [role="option"]';

/** The picker of recent repositories, on this machine and the others. */
export class RecentPickerDriver {
	constructor(private readonly clock: AppClock) {}

	/** Opens the recent picker the way the user does, with Cmd+R. */
	async open(): Promise<void> {
		await this.clock.settled();
		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);

		await waitFor("the recent picker", () =>
			document.querySelector("dialog[open]"),
		);
	}

	/** What each option the recent picker lists reads, its words joined by
	 *  single spaces. */
	options(): string[] {
		return Array.from(document.querySelectorAll(OPTION)).map(textOf);
	}

	/** Chooses the recent picker's option that starts with `words`, once the
	 *  picker lists it. */
	async choose(words: string): Promise<void> {
		await this.#press(`the option ${words}`, (text) => text.startsWith(words));
	}

	/** Goes into `machine` in the recent picker, once the picker says it
	 *  shares, and returns once the picker lists what is recent there. */
	async enterMachine(machine: string): Promise<void> {
		const sharing = `${machine} Sharing`;
		await this.#press(`the option ${sharing}`, (text) => text === sharing);

		await waitFor(`the recent picker in ${machine}`, () =>
			document.querySelector(
				`dialog[open] input[aria-label="Search ${machine}"]`,
			),
		);
	}

	/** Shows the hidden folders on the Mac the recent picker is browsing, with
	 *  Cmd+Shift+. in its field, once the picker browses one. */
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

	/** Presses the option whose text `matches`, once the picker lists it. */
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
