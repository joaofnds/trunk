import { fireEvent, screen, within } from "@testing-library/svelte";

export async function openFontSettings(): Promise<HTMLElement> {
	await fireEvent.keyDown(window, { key: ",", metaKey: true });
	const dialog = await screen.findByRole("dialog", { name: "Settings" });
	await fireEvent.click(within(dialog).getByRole("option", { name: "Fonts" }));

	return dialog;
}

export async function chooseFont(
	control: HTMLElement,
	family: string,
): Promise<void> {
	await fireEvent.click(control);
	const field = await screen.findByRole("combobox", { name: "Find a font" });
	await fireEvent.input(field, { target: { value: family } });
	await fireEvent.click(await screen.findByRole("option", { name: family }));
}
