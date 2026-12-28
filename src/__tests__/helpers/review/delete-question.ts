import { fireEvent, screen, within } from "@testing-library/svelte";
import type { Review } from "../../../lib/command-replies.js";
import { repliesShown } from "../replies-shown.js";
import { ShownReviewList } from "./shown-review-list.js";

export function deleteQuestion(): HTMLElement {
	return screen.getByRole("group", { name: /^Delete / });
}

export async function askToDelete(review: Review): Promise<void> {
	const list = await ShownReviewList.of(review);
	await list.choose(review, "Delete");
}

export async function answerDeletion(name: string): Promise<void> {
	await fireEvent.click(within(deleteQuestion()).getByRole("button", { name }));
	await repliesShown();
}

/** Answers whether anything was left to handle the key. */
export function pressEscape(): Promise<boolean> {
	return fireEvent.keyDown(document.activeElement ?? document.body, {
		key: "Escape",
	});
}
