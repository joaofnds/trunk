import { fireEvent, within } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";
import { cardSaying } from "./review-panel-keys.js";

export function repliedNote(): HTMLElement {
	return cardSaying("on the commit");
}

export function replyField(): HTMLElement {
	return within(repliedNote()).getByRole("textbox", { name: "Reply" });
}

export async function clickInNote(name: string): Promise<void> {
	await fireEvent.click(within(repliedNote()).getByRole("button", { name }));
	await repliesShown();
}
