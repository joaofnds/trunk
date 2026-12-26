import { fireEvent, screen, within } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";

export function sendOffer(): HTMLElement | null {
	return screen.queryByRole("button", { name: /^Send/ });
}

export async function confirmSending(question: HTMLElement): Promise<void> {
	await fireEvent.click(within(question).getByRole("button", { name: "Send" }));
	await repliesShown();
}
