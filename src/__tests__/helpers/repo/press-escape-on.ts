import { fireEvent } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";

export async function pressEscapeOn(field: HTMLElement): Promise<void> {
	field.focus();
	await fireEvent.keyDown(field, { key: "Escape" });
	await repliesShown();
}
