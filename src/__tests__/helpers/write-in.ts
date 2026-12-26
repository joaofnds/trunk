import { fireEvent, screen } from "@testing-library/svelte";

export function fieldNamed(label: string): HTMLTextAreaElement {
	return screen.getByRole<HTMLTextAreaElement>("textbox", { name: label });
}

export async function writeIn(label: string, text: string): Promise<void> {
	await fireEvent.input(fieldNamed(label), { target: { value: text } });
}

export async function sendWithKeys(label: string): Promise<void> {
	await fireEvent.keyDown(fieldNamed(label), { key: "Enter", metaKey: true });
}

export async function pressEscapeIn(label: string): Promise<void> {
	await fireEvent.keyDown(fieldNamed(label), { key: "Escape" });
}
