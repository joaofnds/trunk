import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import RecentReposPicker from "../../components/picker/RecentReposPicker.svelte";
import { clockContext } from "./clock-context.js";
import { repliesShown } from "./replies-shown.js";

type PickerProps = ComponentProps<typeof RecentReposPicker>;

export const RECENT_SEARCH = "Search recent repositories";

export const twoRecent = [
	{ name: "trunk", path: "/Users/test/code/trunk" },
	{ name: "dotfiles", path: "/Users/test/code/dotfiles" },
];

/** The picker of a repository to open, and what it was asked for. */
export class ShownPicker {
	/** Each repository picked, or "choose" where a folder choice was asked for. */
	readonly picked: unknown[] = [];
	closes = 0;
	readonly #view = render(RecentReposPicker, {
		props: {
			openingName: undefined,
			onpick: (...[repository]: Parameters<PickerProps["onpick"]>) => {
				this.picked.push(repository ?? "choose");
			},
			onclose: () => {
				this.closes += 1;
			},
		},
		context: clockContext(),
	});

	private constructor() {}

	static async show(): Promise<ShownPicker> {
		const picker = new ShownPicker();
		await repliesShown();

		return picker;
	}

	/** Takes the picker off the page. */
	remove(): void {
		this.#view.unmount();
	}
}

/** The first word of each option, in the list's order. */
export function optionNames(): string[] {
	return screen
		.getAllByRole("option")
		.map((option) => option.textContent?.trim().split(/\s+/)[0] ?? "");
}

/** The stretches of the option `name` that a search marks. */
export function markedIn(name: RegExp): (string | null)[] {
	return Array.from(
		screen.getByRole("option", { name }).querySelectorAll("mark"),
	).map((mark) => mark.textContent);
}

/** Clicks the option `name` and waits for what it leads to. */
export async function pick(name: string | RegExp): Promise<void> {
	await fireEvent.click(screen.getByRole("option", { name }));
	await repliesShown();
}

export function searchNamed(name: string): HTMLInputElement {
	return screen.getByRole("textbox", { name });
}

export async function searchFor(name: string, text: string): Promise<void> {
	await fireEvent.input(searchNamed(name), { target: { value: text } });
	await repliesShown();
}

/** Presses `key` in the search field `name`. */
export async function keyIn(
	name: string,
	key: string,
	modifiers: KeyboardEventInit & { keyCode?: number } = {},
): Promise<void> {
	await fireEvent.keyDown(searchNamed(name), { key, ...modifiers });
	await repliesShown();
}
