import { fireEvent, screen, within } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";

export async function openNoteComposer(): Promise<void> {
	await fireEvent.click(screen.getAllByText("Add note")[0]);
	await repliesShown();
}

export function noteComposer() {
	return within(screen.getByRole("group", { name: "Note on aaaaaaa" }));
}

export function addNoteButton(): HTMLElement {
	return noteComposer().getByRole("button", { name: "Add note" });
}

export async function writeNote(text: string): Promise<void> {
	await fireEvent.input(screen.getByRole("textbox"), {
		target: { value: text },
	});
}
