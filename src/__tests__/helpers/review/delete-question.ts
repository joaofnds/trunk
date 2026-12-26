import { fireEvent, screen, within } from "@testing-library/svelte";
import type { Review } from "../../../lib/command-replies.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";
import { ShownReviewList } from "./shown-review-list.js";

export function deleteQuestion(): HTMLElement {
	return screen.getByRole("group", { name: /^Delete / });
}

export async function askToDelete(review: Review): Promise<void> {
	await ShownReviewList.of(review);
	await press(`Delete review ${review.id}`);
}

export async function answerDeletion(name: string): Promise<void> {
	await fireEvent.click(within(deleteQuestion()).getByRole("button", { name }));
	await repliesShown();
}
