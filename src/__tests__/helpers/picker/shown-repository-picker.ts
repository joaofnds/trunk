import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import RecentReposPicker from "../../../components/picker/RecentReposPicker.svelte";
import { ViewSettings } from "../../../lib/view-settings.svelte.js";
import { clockContext } from "../clock-context.js";
import { repliesShown } from "../replies-shown.js";

type PickerProps = ComponentProps<typeof RecentReposPicker>;

export const RECENT_SEARCH = "Search recent repositories";

export const twoRecent = [
	{ name: "trunk", path: "/Users/test/code/trunk" },
	{ name: "dotfiles", path: "/Users/test/code/dotfiles" },
];

export class ShownPicker {
	readonly picked: unknown[] = [];
	closes = 0;
	readonly #view: ReturnType<typeof render>;

	private constructor({ hiddenFolders }: ViewSettings) {
		this.#view = render(RecentReposPicker, {
			props: {
				openingName: undefined,
				hiddenFolders,
				onpick: (...[repository]: Parameters<PickerProps["onpick"]>) => {
					this.picked.push(repository ?? "choose");
				},
				onclose: () => {
					this.closes += 1;
				},
			},
			context: clockContext(),
		});
	}

	static async show(settings = new ViewSettings()): Promise<ShownPicker> {
		const picker = new ShownPicker(settings);
		await repliesShown();

		return picker;
	}

	remove(): void {
		this.#view.unmount();
	}
}

export function optionNames(): string[] {
	return screen
		.getAllByRole("option")
		.map((option) => option.textContent?.trim().split(/\s+/)[0] ?? "");
}

export function markedIn(name: RegExp): (string | null)[] {
	return Array.from(
		screen.getByRole("option", { name }).querySelectorAll("mark"),
	).map((mark) => mark.textContent);
}

export async function pick(name: string | RegExp): Promise<void> {
	await fireEvent.click(screen.getByRole("option", { name }));
	await repliesShown();
}

export function searchNamed(name: string): HTMLInputElement {
	return screen.getByRole("combobox", { name });
}

export async function searchFor(name: string, text: string): Promise<void> {
	await fireEvent.input(searchNamed(name), { target: { value: text } });
	await repliesShown();
}

export async function keyIn(
	name: string,
	key: string,
	modifiers: KeyboardEventInit & { keyCode?: number } = {},
): Promise<void> {
	await fireEvent.keyDown(searchNamed(name), { key, ...modifiers });
	await repliesShown();
}

export const optionNamed = (name: string | RegExp) =>
	screen.getByRole("option", { name });

export const TOGGLE = "Show hidden folders";

export const folderToggle = () => screen.getByRole("button", { name: TOGGLE });
