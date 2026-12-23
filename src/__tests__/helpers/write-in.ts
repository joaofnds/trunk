import { fireEvent, screen } from "@testing-library/svelte";

/** The field labelled `label`, which a button of the same name can sit beside. */
export function fieldNamed(label: string): HTMLTextAreaElement {
	return screen.getByRole<HTMLTextAreaElement>("textbox", { name: label });
}

/** Puts `text` in the field labelled `label` in place of what it held. */
export async function writeIn(label: string, text: string): Promise<void> {
	await fireEvent.input(fieldNamed(label), { target: { value: text } });
}

/** Sends what the field labelled `label` holds from the keyboard. */
export async function sendWithKeys(label: string): Promise<void> {
	await fireEvent.keyDown(fieldNamed(label), { key: "Enter", metaKey: true });
}
