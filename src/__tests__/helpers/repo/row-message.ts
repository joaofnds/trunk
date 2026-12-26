import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";

export function draftSummary(): HTMLElement {
	return screen.getByTestId("commit-form-subject");
}

export async function writeSummary(text: string): Promise<void> {
	await fireEvent.input(draftSummary(), { target: { value: text } });
}

export function rowMessage(): Promise<HTMLElement> {
	return screen.findByRole("button", { name: /edit commit summary/ });
}

export async function pressRowMessage(): Promise<void> {
	await fireEvent.click(await rowMessage());
	await repliesShown();
}
