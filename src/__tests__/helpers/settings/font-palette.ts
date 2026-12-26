import { fireEvent, screen, within } from "@testing-library/svelte";
import { findButton } from "../button-named.js";

export async function openPalette(name: string): Promise<HTMLElement> {
	await fireEvent.click(await findButton(name));

	return screen.findByRole("dialog");
}

export function fontsListed(palette: HTMLElement): string[] {
	return within(palette)
		.getAllByRole("option")
		.map((option) => option.getAttribute("aria-label") ?? "");
}

export async function typeFont(
	palette: HTMLElement,
	name: string,
): Promise<HTMLElement> {
	const field = within(palette).getByRole("combobox");
	await fireEvent.input(field, { target: { value: name } });

	return field;
}
